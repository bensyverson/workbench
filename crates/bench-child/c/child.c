/* The child process of the C engine: a server over stdin and stdout that holds the Program's linear
 * memory and runs its entry wrappers. bench-child appends this to bench-c's unit, after the glue it
 * writes: CH_LIMIT, CH_STACK, ch_hook, ch_alloc and ch_drop. The session's logic stays in the
 * parent (bench-lir's Resident); this only reads, writes, allocates, drops, adds counts and calls. The protocol
 * is bench-child's src/pipe.rs; every number is little-endian, as this host's is. */
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

static void ch_get(void *p, size_t n) {
  if (n && fread(p, 1, n, stdin) != n) exit(0); /* the parent is gone */
}
static void ch_put(const void *p, size_t n) {
  if (n && fwrite(p, 1, n, stdout) != n) exit(3);
}
static u32 ch_get32(void) { u32 v; ch_get(&v, 4); return v; }
static u64 ch_get64(void) { u64 v; ch_get(&v, 8); return v; }
static void ch_put8(uint8_t v) { ch_put(&v, 1); }
static void ch_put32(u32 v) { ch_put(&v, 4); }
static void ch_flush(void) {
  if (fflush(stdout)) exit(3);
}
static void ch_text(uint8_t tag, const char *why) {
  u32 n = (u32)strlen(why);
  ch_put8(tag);
  ch_put32(n);
  ch_put(why, n);
  ch_flush();
}

/* the platform functions: the blob store is the parent's, asked while a call runs */
i32 bench_blob_size(const uint8_t *hash, u32 len) {
  ch_put8('S');
  ch_put32(len);
  ch_put(hash, len);
  ch_flush();
  return (i32)ch_get32();
}
void bench_blob_copy(const uint8_t *hash, u32 len, u32 from, uint8_t *dst, u32 n) {
  ch_put8('B');
  ch_put32(len);
  ch_put(hash, len);
  ch_put32(from);
  ch_put32(n);
  ch_flush();
  u32 got = ch_get32();
  if (got > n) exit(4);
  ch_get(dst, got);
}

static void ch_reset_frames(Cx *x) {
  x->frames = 0;
  x->words = 0;
  x->last_enter = 0;
}

/* the pages of memory the parent expects to read once a call is done, sent with its answer */
#define CH_PAGE 4096u
#define CH_WANTED 32u

static void ch_put_range(Cx *x, u32 at, u32 n) {
  u32 have = at < x->mem_len ? x->mem_len - at : 0;
  if (n > have) n = have;
  ch_put32(n);
  ch_put(x->mem + at, n);
}

static void *ch_serve(void *arg) {
  Cx *x = (Cx *)arg;
  const char *volatile lost = 0; /* a drop that failed: said at the next call, as drops have no answer */
  ch_put8('h'); /* the thread exists: the parent may speak */
  ch_flush();
  for (;;) {
    uint8_t op;
    ch_get(&op, 1);
    switch (op) {
    case 'Z': { /* start over under a budget */
      u64 steps = ch_get64(), cells = ch_get64();
      u32 depth = ch_get32();
      volatile int ok = 0;
      if (setjmp(x->fail) == 0) { bench_begin(x, steps, cells, depth); ok = 1; }
      ch_put8((uint8_t)ok);
      ch_flush();
      break;
    }
    case 'W': { /* no reply */
      u32 at = ch_get32(), n = ch_get32();
      if ((u64)at + n > x->mem_len) exit(4);
      ch_get(x->mem + at, n);
      break;
    }
    case 'R': {
      u32 at = ch_get32(), n = ch_get32();
      ch_put_range(x, at, n);
      ch_flush();
      break;
    }
    case 'K': {
      u32 min = ch_get32();
      volatile u32 p = 0;
      if (setjmp(x->fail) == 0) p = bench_chunk(x, min);
      ch_put32(p);
      ch_flush();
      break;
    }
    case 'A': {
      u32 size = ch_get32();
      volatile u32 p = 0;
      ch_reset_frames(x);
      if (setjmp(x->fail) == 0) {
        u32 v = 0;
        if (ch_alloc(x, size, &v) == 0) p = v;
      }
      ch_put32(p);
      ch_flush();
      break;
    }
    case 'D': { /* no reply */
      u32 at = ch_get32(), heap = ch_get32();
      ch_reset_frames(x);
      if (setjmp(x->fail) == 0) ch_drop(x, at, heap);
      else lost = "a block could not be dropped";
      break;
    }
    case 'L': { /* one more count on each block, but not on an immortal one; no reply */
      for (u32 n = ch_get32(); n; n--) {
        u32 at = ch_get32(), count;
        if ((u64)at + 4 > x->mem_len) exit(4);
        memcpy(&count, x->mem + at, 4);
        if (count) count++;
        memcpy(x->mem + at, &count, 4);
      }
      break;
    }
    case 'C': {
      u32 hook = ch_get32(), args = ch_get32(), res = ch_get32();
      u32 wanted = ch_get32(), pages[CH_WANTED];
      if (wanted > CH_WANTED) exit(4);
      ch_get(pages, 4 * (size_t)wanted);
      volatile int status = -1;
      ch_reset_frames(x);
      x->why = "no such hook";
      if (setjmp(x->fail) == 0) status = ch_hook(x, hook, args, res);
      else status = rb_get32(x, RB_TRAP_KIND) ? 2 : -1; /* a halt with a trap record is the run's trap */
      if (lost) ch_text('i', lost);
      else if (status < 0) ch_text('i', x->why);
      else {
        ch_put8('r');
        ch_put32((u32)status);
        for (u32 i = 0; i < wanted; i++) ch_put_range(x, pages[i] * CH_PAGE, CH_PAGE);
        ch_flush();
      }
      break;
    }
    default:
      exit(4);
    }
  }
}

int main(int argc, char **argv) {
  /* named, not asked for: a parent gone before this line would otherwise pass for the real one */
  pid_t parent = argc > 1 ? (pid_t)strtol(argv[1], 0, 10) : getppid();
  static char in_buf[1 << 16], out_buf[1 << 16];
  setvbuf(stdin, in_buf, _IOFBF, sizeof in_buf);
  setvbuf(stdout, out_buf, _IOFBF, sizeof out_buf);
  Cx *x = (Cx *)calloc(1, sizeof *x);
  if (x) x->mem = (uint8_t *)calloc(CH_LIMIT, 1);
  if (!x || !x->mem) {
    ch_text('e', "cannot allocate the Program's linear memory");
    return 2;
  }
  x->mem_limit = CH_LIMIT;
  pthread_attr_t attr;
  pthread_t thread;
  if (pthread_attr_init(&attr) || pthread_attr_setstacksize(&attr, CH_STACK)) {
    ch_text('e', "cannot give the Program's thread the stack its frame ceiling needs");
    return 2;
  }
  if (pthread_create(&thread, &attr, ch_serve, x)) {
    ch_text('e', "cannot give the Program's thread the stack its frame ceiling needs");
    return 2;
  }
  for (;;) { /* the thread serves; this one watches */
    usleep(50000);
    /* a signal ended the parent mid-call: nothing will read the answer */
    if (getppid() != parent) _exit(0);
    if (ch_leave) { /* a test's fault: gone once the parent has read what the call made */
      usleep(300000);
      _exit(7);
    }
  }
}

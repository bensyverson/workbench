// Lens Bench's ray tracer (examples/gallery/lens-bench/lensbench/optics/trace.js) in Rust, operation for operation.
// Job layout (f64 words): [nsurf, stopI, rs, nrays], then nsurf x [z, r, c, semi, nF, nd, nC, stop], then
// nrays x [px, py, w, dist, theta, height]. Result per ray, 9 words: [kind, at, x, y, z, dx, dy, dz, npts].
use std::sync::atomic::{AtomicU32, Ordering};

const ZL: f64 = -12.0;
pub const SURF_WORDS: usize = 8;
pub const RAY_WORDS: usize = 6;
pub const OUT_WORDS: usize = 9;

/// 0 = V8's Math.hypot algorithm (Kahan sum, scaled by the max); 1 = libm hypot.
static HYPOT_MODE: AtomicU32 = AtomicU32::new(0);

pub const KIND_NULL: f64 = 0.0; // aimedRay returned null
pub const KIND_MISS: f64 = 1.0; // ok: false, blocked: false
pub const KIND_TIR: f64 = 2.0; // ok: false, blocked: true
pub const KIND_BLOCKED: f64 = 3.0; // ok: true, blocked: true
pub const KIND_THROUGH: f64 = 4.0; // ok: true, blocked: false

fn hypot3(a: f64, b: f64, c: f64) -> f64 {
    if HYPOT_MODE.load(Ordering::Relaxed) == 1 {
        return a.hypot(b).hypot(c);
    }
    let v = [a.abs(), b.abs(), c.abs()];
    let mut max = 0.0f64;
    for &x in &v {
        if x.is_nan() {
            return f64::NAN;
        }
        if x > max {
            max = x;
        }
    }
    if max == f64::INFINITY {
        return f64::INFINITY;
    }
    if max == 0.0 {
        return 0.0;
    }
    let mut sum = 0.0f64;
    let mut comp = 0.0f64;
    for &x in &v {
        let n = x / max;
        let summand = n * n - comp;
        let prelim = sum + summand;
        comp = (prelim - sum) - summand;
        sum = prelim;
    }
    sum.sqrt() * max
}

fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

#[derive(Clone, Copy)]
pub struct Surf {
    z: f64,
    r: f64,
    c: f64,
    semi: f64,
    n: [f64; 3],
    stop: bool,
}

pub struct Sys<'a> {
    words: &'a [f64],
    nsurf: usize,
    stop_i: i64,
    rs: f64,
}

impl<'a> Sys<'a> {
    pub fn parse(words: &'a [f64]) -> Sys<'a> {
        Sys { words, nsurf: words[0] as usize, stop_i: words[1] as i64, rs: words[2] }
    }
    #[inline]
    fn surf(&self, i: usize) -> Surf {
        let o = 4 + i * SURF_WORDS;
        let w = self.words;
        Surf { z: w[o], r: w[o + 1], c: w[o + 2], semi: w[o + 3], n: [w[o + 4], w[o + 5], w[o + 6]], stop: w[o + 7] != 0.0 }
    }
}

#[derive(Clone, Copy)]
struct Ray {
    x: f64,
    y: f64,
    z: f64,
    dx: f64,
    dy: f64,
    dz: f64,
}

struct Trace {
    kind: f64,
    at: f64,
    ray: Ray,
    npts: f64,
}

fn trace_ray(sys: &Sys, w: usize, ray: Ray, up_to: i64, no_clip: bool) -> Trace {
    let Ray { mut x, mut y, mut z, mut dx, mut dy, mut dz } = ray;
    let mut npts = 1.0;
    let last = if up_to < 0 { sys.nsurf as i64 - 1 } else { up_to };
    let mut n = 1.0f64;
    let fail = |kind: f64, at: f64, npts: f64, ray: Ray| Trace { kind, at, ray, npts };
    let mut i = 0i64;
    while i <= last {
        let s = sys.surf(i as usize);
        let lz = z - s.z;
        let t;
        if s.c == 0.0 {
            if dz < 1e-9 {
                return fail(KIND_MISS, 0.0, npts, Ray { x, y, z, dx, dy, dz });
            }
            t = -lz / dz;
        } else {
            let b = x * dx + y * dy + lz * dz - s.r * dz;
            let c = x * x + y * y + lz * lz - 2.0 * s.r * lz;
            let disc = b * b - c;
            if disc < 0.0 {
                return fail(KIND_MISS, 0.0, npts, Ray { x, y, z, dx, dy, dz });
            }
            t = -b - sign(s.r) * disc.sqrt();
        }
        if t < -1e-6 {
            return fail(KIND_MISS, 0.0, npts, Ray { x, y, z, dx, dy, dz });
        }
        x += t * dx;
        y += t * dy;
        z += t * dz;
        npts += 1.0;
        let lim = if s.stop { sys.rs } else { s.semi };
        if !no_clip && x * x + y * y > lim * lim * 1.000001 {
            return fail(KIND_BLOCKED, i as f64, npts, Ray { x, y, z, dx, dy, dz });
        }
        let n2 = s.n[w];
        if n2 != n {
            let mut nx = 0.0;
            let mut ny = 0.0;
            let mut nz = -1.0;
            if s.c != 0.0 {
                nx = x / s.r;
                ny = y / s.r;
                nz = (z - s.z - s.r) / s.r;
            }
            let cosi = -(dx * nx + dy * ny + dz * nz);
            let eta = n / n2;
            let k = 1.0 - eta * eta * (1.0 - cosi * cosi);
            if k < 0.0 {
                return fail(KIND_TIR, i as f64, npts, Ray { x, y, z, dx, dy, dz });
            }
            let f = eta * cosi - k.sqrt();
            dx = eta * dx + f * nx;
            dy = eta * dy + f * ny;
            dz = eta * dz + f * nz;
            n = n2;
        }
        i += 1;
    }
    fail(KIND_THROUGH, 0.0, npts, Ray { x, y, z, dx, dy, dz })
}

#[derive(Clone, Copy)]
struct Cfg {
    dist: f64,
    theta: f64,
    height: f64,
}

fn launch(cfg: Cfg, qx: f64, qy: f64) -> Ray {
    let mut dx = 0.0;
    let dy;
    let dz;
    if cfg.dist == 0.0 {
        dy = -cfg.theta.sin();
        dz = cfg.theta.cos();
    } else {
        let vy = qy - cfg.height;
        let len = hypot3(qx, vy, cfg.dist);
        dx = qx / len;
        dy = vy / len;
        dz = cfg.dist / len;
    }
    let t = -ZL / dz;
    Ray { x: qx - t * dx, y: qy - t * dy, z: ZL, dx, dy, dz }
}

fn aimed_ray(sys: &Sys, w: usize, cfg: Cfg, px: f64, py: f64) -> Trace {
    let null = Trace { kind: KIND_NULL, at: 0.0, ray: Ray { x: 0.0, y: 0.0, z: 0.0, dx: 0.0, dy: 0.0, dz: 0.0 }, npts: 0.0 };
    let tx = px * sys.rs;
    let ty = py * sys.rs;
    let zs = sys.surf(sys.stop_i as usize).z;
    let mut qx = tx;
    let mut qy = ty;
    if cfg.dist == 0.0 {
        qy -= (-cfg.theta.sin() / cfg.theta.cos()) * zs;
    } else {
        let u = cfg.dist / (zs + cfg.dist);
        qx = tx * u;
        qy = cfg.height + (ty - cfg.height) * u;
    }
    let mut sx = 1.0f64;
    let mut sy = 1.0f64;
    let mut prev: Option<(f64, f64, f64, f64)> = None;
    for _ in 0..12 {
        let r = trace_ray(sys, w, launch(cfg, qx, qy), sys.stop_i, true);
        if r.kind != KIND_THROUGH {
            return null;
        }
        let ex = tx - r.ray.x;
        let ey = ty - r.ray.y;
        if ex.abs() < 1e-6 && ey.abs() < 1e-6 {
            return trace_ray(sys, w, launch(cfg, qx, qy), -1, false);
        }
        if let Some((pqx, pqy, prx, pry)) = prev {
            let gx = if (qx - pqx).abs() > 1e-12 { (r.ray.x - prx) / (qx - pqx) } else { sx };
            let gy = if (qy - pqy).abs() > 1e-12 { (r.ray.y - pry) / (qy - pqy) } else { sy };
            if gx > 0.05 && gx < 20.0 {
                sx = gx;
            }
            if gy > 0.05 && gy < 20.0 {
                sy = gy;
            }
        }
        prev = Some((qx, qy, r.ray.x, r.ray.y));
        qx += ex / sx;
        qy += ey / sy;
    }
    null
}

fn write(out: &mut [f64], t: &Trace) {
    out[0] = t.kind;
    out[1] = t.at;
    if t.kind != KIND_THROUGH {
        // the JS result has no final position for these kinds
        out[2..8].fill(0.0);
        out[8] = t.npts;
        return;
    }
    out[2] = t.ray.x;
    out[3] = t.ray.y;
    out[4] = t.ray.z;
    out[5] = t.ray.dx;
    out[6] = t.ray.dy;
    out[7] = t.ray.dz;
    out[8] = t.npts;
}

/// Traces every ray of the job; `out` holds nrays x OUT_WORDS.
pub fn batch(job: &[f64], out: &mut [f64]) {
    let sys = Sys::parse(job);
    let nrays = job[3] as usize;
    let base = 4 + sys.nsurf * SURF_WORDS;
    for k in 0..nrays {
        let o = base + k * RAY_WORDS;
        let cfg = Cfg { dist: job[o + 3], theta: job[o + 4], height: job[o + 5] };
        let t = aimed_ray(&sys, job[o + 2] as usize, cfg, job[o], job[o + 1]);
        write(&mut out[k * OUT_WORDS..(k + 1) * OUT_WORDS], &t);
    }
}

pub fn set_hypot_mode(m: u32) {
    HYPOT_MODE.store(m, Ordering::Relaxed);
}

// ---- raw wasm exports ----

/// Reserves n f64 words in linear memory and returns the byte address (never freed: a spike).
#[no_mangle]
pub extern "C" fn alloc(n: usize) -> *mut f64 {
    let mut v: Vec<f64> = Vec::with_capacity(n);
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Traces the job's nrays rays into out.
///
/// # Safety
/// `job` must point to a job of `job_words` words and `out` to nrays x 9 words.
#[no_mangle]
pub unsafe extern "C" fn aim_batch(job: *const f64, job_words: usize, out: *mut f64) {
    let j = std::slice::from_raw_parts(job, job_words);
    let n = j[3] as usize;
    batch(j, std::slice::from_raw_parts_mut(out, n * OUT_WORDS));
}

/// One ray, scalars in; the system is the job's header and surfaces. Returns the kind and fills out (9 words).
///
/// # Safety
/// `sys` must point to a job header and its surfaces; `out` to 9 words.
#[no_mangle]
pub unsafe extern "C" fn aim_one(sys: *const f64, nsurf: usize, px: f64, py: f64, w: f64, dist: f64, theta: f64, height: f64, out: *mut f64) -> f64 {
    let words = std::slice::from_raw_parts(sys, 4 + nsurf * SURF_WORDS);
    let s = Sys::parse(words);
    let t = aimed_ray(&s, w as usize, Cfg { dist, theta, height }, px, py);
    write(std::slice::from_raw_parts_mut(out, OUT_WORDS), &t);
    t.kind
}

#[no_mangle]
pub extern "C" fn set_hypot(m: u32) {
    set_hypot_mode(m);
}

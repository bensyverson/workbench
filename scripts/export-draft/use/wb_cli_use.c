/* Calls every function of wb_cli.h once and prints what each answered (check.sh holds the names printed
 * to the header's prototypes). Included twice: the guard must hold. */
#include "../wb_cli.h"
#include "../wb_cli.h"

#include <stdio.h>

int main(void) {
  wb_cli *cli = wb_cli_new(NULL, NULL);
  printf("wb_cli_new %d\n", cli != NULL);
  printf("wb_cli_host %d\n", wb_cli_host(cli) != NULL);
  wb_Blob blob;
  const char *name = NULL;
  printf("wb_cli_file %d %s %lld\n", wb_cli_file(cli, "data/people.csv", &blob, &name), name, (long long)blob.size);
  printf("wb_cli_now %lld\n", (long long)wb_cli_now().epochMs);
  wb_WallTime t;
  printf("wb_cli_time %d\n", wb_cli_time("2026-12-12T09:00:00Z", &t));
  printf("wb_cli_date %d %d\n", wb_cli_date("2026-12-12", &t), wb_cli_date("12/12/2026", &t));
  wb_cli_free(cli);
  printf("wb_cli_free done\n");
  return 0;
}

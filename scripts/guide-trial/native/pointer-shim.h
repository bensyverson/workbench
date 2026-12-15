/* Included into the leg's main.c alone by check-macos.js (cc -include): the leg's three seams get other names, so
 * pointer-driver.c can stand in for the platform's pointer, calling the leg's own pointer code where a person would
 * press and drag. The leg's source is not changed. */
#define wb_macos_setup leg_setup
#define wb_macos_draw leg_draw
#define wb_macos_pointer leg_pointer

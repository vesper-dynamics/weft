// Optional PTY replay using libvterm. The fixture fixes the grid at 42 x 9.
#include <assert.h>
#include <stdio.h>
#include <string.h>
#include <vterm.h>

static int pushed;
static int scroll(int width, const VTermScreenCell *cells, void *data) {
    ++pushed;
    return 1;
}

int main(void) {
    char stream[262144] = {0}, before[8192], after[8192];
    size_t n = fread(stream, 1, sizeof stream - 1, stdin);
    char *enter = strstr(stream, "\033[?1049h");
    assert(enter && n < sizeof stream - 1);
    char *next;
    while ((next = strstr(enter + 1, "\033[?1049h"))) enter = next;
    VTerm *term = vterm_new(9, 42);
    vterm_set_utf8(term, 1);
    VTermScreen *screen = vterm_obtain_screen(term);
    VTermScreenCallbacks callbacks = {.sb_pushline = scroll};
    vterm_screen_set_callbacks(screen, &callbacks, NULL);
    vterm_screen_enable_altscreen(screen, 1);
    vterm_screen_reset(screen, 1);
    VTermRect area = {0, 9, 0, 42};
    VTermPos a, b;
    vterm_input_write(term, stream, enter - stream);
    int history = pushed;
    vterm_state_get_cursorpos(vterm_obtain_state(term), &a);
    size_t len = vterm_screen_get_text(screen, before, sizeof before, area);
    assert(history > 0 && a.row == 8);
    vterm_input_write(term, enter, n - (enter - stream));
    vterm_state_get_cursorpos(vterm_obtain_state(term), &b);
    assert(len == vterm_screen_get_text(screen, after, sizeof after, area));
    assert(!memcmp(before, after, len));
    fprintf(stderr,"%d %d (%d,%d) (%d,%d)\n",history,pushed,a.row,a.col,b.row,b.col);
    assert(history == pushed && a.row == b.row && a.col == b.col);
    vterm_free(term);
}

// Optional replay against Kwi's terminal engine (libghostty-vt 1.1).
// Compare text, styles, cursor and scrollback while each image is present.
#include <assert.h>
#include <ghostty/vt.h>
#include <stdio.h>
#include <string.h>

#define OK(call) assert((call) == GHOSTTY_SUCCESS)
#define GET(key, value) OK(ghostty_terminal_get(term, GHOSTTY_TERMINAL_DATA_##key, &value))
static void inspect(GhosttyTerminal term, bool open) {
    GhosttyKittyGraphics graphics;
    GhosttyKittyGraphicsPlacementIterator it;
    GET(KITTY_GRAPHICS, graphics);
    OK(ghostty_kitty_graphics_placement_iterator_new(NULL, &it));
    OK(ghostty_kitty_graphics_get(graphics, GHOSTTY_KITTY_GRAPHICS_DATA_PLACEMENT_ITERATOR, &it));
    assert(ghostty_kitty_graphics_placement_next(it) == open);
    if (open) {
        int32_t z, x, y;
        uint32_t id;
        OK(ghostty_kitty_graphics_placement_get(it, GHOSTTY_KITTY_GRAPHICS_PLACEMENT_DATA_Z, &z));
        OK(ghostty_kitty_graphics_placement_get(it, GHOSTTY_KITTY_GRAPHICS_PLACEMENT_DATA_IMAGE_ID, &id));
        GhosttyKittyGraphicsImage image = ghostty_kitty_graphics_image(graphics, id);
        assert(image && z > 0);
        OK(ghostty_kitty_graphics_placement_viewport_pos(it, image, term, &x, &y));
        assert(x >= 0 && y >= 0 && x < 92 && y < 29);
        assert(!ghostty_kitty_graphics_placement_next(it));
    }
    ghostty_kitty_graphics_placement_iterator_free(it);
}

int main(int argc, char **argv) {
    bool resize = argc == 2 && strcmp(argv[1], "resize") == 0;
    GhosttyTerminal term;
    GhosttyFormatter fmt;
    GhosttyFormatterFormat vt = GHOSTTY_FORMATTER_FORMAT_VT;
    OK(ghostty_terminal_new(NULL, &term, 92, 30));
    OK(ghostty_terminal_resize(term, 92, 30, 9, 19));
    OK(ghostty_formatter_terminal_new(NULL, &fmt, term));
    OK(ghostty_formatter_set(fmt, GHOSTTY_FORMATTER_OPT_EMIT, &vt));
    uint8_t before[65536], current[65536], chunk[4096];
    size_t initial = 0, history = 0;
    uint16_t col = 0, row = 0;
    for (int i = 0; i < 5; ++i) {
        if (resize && (i == 2 || i == 3))
            OK(ghostty_terminal_resize(term, i == 2 ? 85 : 92, 30, 9, 19));
        uint32_t n;
        assert(fread(&n, sizeof n, 1, stdin) == 1);
        while (n) {
            size_t len = n < sizeof chunk ? n : sizeof chunk;
            assert(fread(chunk, 1, len, stdin) == len);
            ghostty_terminal_vt_write(term, chunk, len);
            n -= len;
        }
        size_t len, scroll;
        uint16_t x, y;
        bool visible;
        GET(CURSOR_X, x);
        GET(CURSOR_Y, y);
        GET(CURSOR_VISIBLE, visible);
        GET(SCROLLBACK_ROWS, scroll);
        bool open = i > 0 && i < 4;
        assert(visible != open);
        inspect(term, open);
        OK(ghostty_formatter_format_buf(fmt, current, sizeof current, &len));
        if (resize) {
            assert(len < sizeof current);
            current[len] = 0;
            assert(strstr((char *)current, "marker"));
            assert((strstr((char *)current, "offline") != NULL) == !open);
        }
        if (i == 0) {
            assert(scroll && y == 29 && len);
            col = x;
            row = y;
            history = scroll;
            initial = len;
            memcpy(before,current,len);
        } else {
            fprintf(stderr,"step %d (%u,%u) (%u,%u) %zu %zu\n",i,col,row,x,y,history,scroll);
            assert(col == x && row == y && history == scroll);
            // The parked grid omits just the badge. Even at 85 columns,
            // the entire styled grid must match its pre-resize parked state.
            static uint8_t parked[65536];
            static size_t parked_len;
            if (resize && open) {
                if (i == 1) {
                    memcpy(parked, current, len);
                    parked_len = len;
                }
                assert(parked_len == len && memcmp(parked, current, len) == 0);
            } else {
                assert(initial == len && memcmp(before,current,len) == 0);
            }
        }
    }
    ghostty_formatter_free(fmt);
    ghostty_terminal_free(term);
}

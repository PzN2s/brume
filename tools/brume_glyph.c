#include <cairo.h>
#include <glib.h>
#include <pango/pangocairo.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MAX_STDIN_BYTES (64u << 10)
#define MAX_TEXT_BYTES 2048u

static int write_all(const uint8_t *buf, size_t n) {
    size_t off = 0;
    while (off < n) {
        size_t w = fwrite(buf + off, 1, n - off, stdout);
        if (w == 0) return 0;
        off += w;
    }
    if (fflush(stdout) != 0) return 0;
    return ferror(stdout) == 0;
}

static int hex_digit(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

static int parse_hex(const char *s, int digits, unsigned int *out) {
    unsigned int v = 0;
    for (int i = 0; i < digits; i++) {
        int d = hex_digit(s[i]);
        if (d < 0) return 0;
        v = (v << 4) | (unsigned int)d;
    }
    *out = v;
    return 1;
}

static void parse_color(const char *hex, unsigned int *r, unsigned int *g, unsigned int *b) {
    unsigned int rr = 255, gg = 255, bb = 255;
    if (hex && hex[0] == '#') {
        size_t len = strlen(hex);
        if (len == 7) {
            if (!parse_hex(hex + 1, 2, &rr) ||
                !parse_hex(hex + 3, 2, &gg) ||
                !parse_hex(hex + 5, 2, &bb)) {
                rr = gg = bb = 255;
            }
        } else if (len == 4) {
            unsigned int r4, g4, b4;
            if (parse_hex(hex + 1, 1, &r4) &&
                parse_hex(hex + 2, 1, &g4) &&
                parse_hex(hex + 3, 1, &b4)) {
                rr = r4 * 17u;
                gg = g4 * 17u;
                bb = b4 * 17u;
            }
        }
    }
    *r = rr & 0xffu;
    *g = gg & 0xffu;
    *b = bb & 0xffu;
}

static PangoAttribute *mk_fg(const char *hex, guint start, guint end) {
    unsigned int r, g, b;
    parse_color(hex, &r, &g, &b);
    PangoAttribute *a = pango_attr_foreground_new((guint16)(r * 257u), (guint16)(g * 257u), (guint16)(b * 257u));
    a->start_index = start;
    a->end_index = end;
    return a;
}

#define STDIN_OK 0
#define STDIN_TOO_LARGE 1
#define STDIN_ERROR 2

static char *read_stdin_all(size_t *out_len, int *err) {
    size_t cap = 4096;
    size_t len = 0;
    char *buf = malloc(cap + 1);
    if (!buf) {
        *err = STDIN_ERROR;
        return NULL;
    }
    for (;;) {
        if (len == cap) {
            size_t ncap = cap * 2;
            if (ncap > (size_t)MAX_STDIN_BYTES + 1u) ncap = (size_t)MAX_STDIN_BYTES + 1u;
            if (ncap <= cap) {
                free(buf);
                *err = STDIN_TOO_LARGE;
                return NULL;
            }
            char *nb = realloc(buf, ncap + 1);
            if (!nb) {
                free(buf);
                *err = STDIN_ERROR;
                return NULL;
            }
            buf = nb;
            cap = ncap;
        }
        size_t n = fread(buf + len, 1, cap - len, stdin);
        if (n == 0) {
            if (ferror(stdin)) {
                free(buf);
                *err = STDIN_ERROR;
                return NULL;
            }
            break;
        }
        len += n;
        if (len > (size_t)MAX_STDIN_BYTES) {
            free(buf);
            *err = STDIN_TOO_LARGE;
            return NULL;
        }
    }
    buf[len] = '\0';
    while (len > 0 && (buf[len - 1] == '\n' || buf[len - 1] == '\r')) {
        buf[--len] = '\0';
    }
    *out_len = len;
    *err = STDIN_OK;
    return buf;
}

static void print_usage(FILE *out) {
    fputs(
        "usage:\n"
        "  brume-glyph <w> <h> <c1> <c2> <c3> <s1> <s2> <s3>\n"
        "  brume-glyph <w> <h> <c1> <c2> <c3> <s1_bytes> <s2_bytes>   (text on stdin, legacy)\n"
        "  brume-glyph --check\n"
        "  brume-glyph --help\n",
        out
    );
}

static int parse_dim(const char *s, long min, long max, int *out) {
    if (!s || *s == '\0') return 0;
    long v = 0;
    for (const char *p = s; *p; p++) {
        if (*p < '0' || *p > '9') return 0;
        long d = *p - '0';
        if (d > max || v > (max - d) / 10) return 0;
        v = v * 10 + d;
    }
    if (v < min || v > max) return 0;
    *out = (int)v;
    return 1;
}

static int parse_offset(const char *s, size_t *out) {
    if (!s || *s == '\0') return 0;
    size_t v = 0;
    for (const char *p = s; *p; p++) {
        if (*p < '0' || *p > '9') return 0;
        size_t d = (size_t)(*p - '0');
        if (v > (SIZE_MAX - d) / 10u) return 0;
        v = v * 10u + d;
    }
    *out = v;
    return 1;
}

static void layout_bounds(PangoLayout *ly, double *x0, double *y0, double *x1, double *y1) {
    PangoRectangle ink, logical;
    pango_layout_get_extents(ly, &ink, &logical);
    double ix0 = (double)ink.x / PANGO_SCALE;
    double iy0 = (double)ink.y / PANGO_SCALE;
    double ix1 = (double)(ink.x + ink.width) / PANGO_SCALE;
    double iy1 = (double)(ink.y + ink.height) / PANGO_SCALE;
    double lx0 = (double)logical.x / PANGO_SCALE;
    double ly0 = (double)logical.y / PANGO_SCALE;
    double lx1 = (double)(logical.x + logical.width) / PANGO_SCALE;
    double ly1 = (double)(logical.y + logical.height) / PANGO_SCALE;
    *x0 = ix0 < lx0 ? ix0 : lx0;
    *y0 = iy0 < ly0 ? iy0 : ly0;
    *x1 = ix1 > lx1 ? ix1 : lx1;
    *y1 = iy1 > ly1 ? iy1 : ly1;
}

int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "--check") == 0) {
        if (printf("brume-glyph ok\n") < 0 || fflush(stdout) != 0) return 1;
        return 0;
    }
    if (argc == 2 && (strcmp(argv[1], "--help") == 0 || strcmp(argv[1], "-h") == 0)) {
        print_usage(stdout);
        if (fflush(stdout) != 0) return 1;
        return 0;
    }

    if (argc != 9 && argc != 8) {
        print_usage(stderr);
        return 1;
    }
    int legacy = (argc == 8);

    int w = 0, h = 0;
    if (!parse_dim(argv[1], 16, 2400, &w) || !parse_dim(argv[2], 16, 1200, &h)) {
        fputs("brume-glyph: invalid width or height (16..2400 x 16..1200)\n", stderr);
        return 1;
    }

    const char *c1 = argv[3], *c2 = argv[4], *c3 = argv[5];
    char *seg[3] = {NULL, NULL, NULL};

    if (!legacy) {
        for (int i = 0; i < 3; i++) {
            seg[i] = g_utf8_make_valid(argv[6 + i], -1);
            if (!seg[i]) {
                for (int j = 0; j < i; j++) g_free(seg[j]);
                return 1;
            }
        }
        for (int i = 2; i >= 0; i--) {
            size_t len = strlen(seg[i]);
            while (len > 0 && (seg[i][len - 1] == '\n' || seg[i][len - 1] == '\r')) {
                seg[i][--len] = '\0';
            }
            if (len > 0) break;
        }
    } else {
        size_t s1 = 0, s2 = 0;
        if (!parse_offset(argv[6], &s1) || !parse_offset(argv[7], &s2)) {
            fputs("brume-glyph: invalid byte offset\n", stderr);
            return 1;
        }
        size_t text_len = 0;
        int read_err = STDIN_OK;
        char *raw = read_stdin_all(&text_len, &read_err);
        if (!raw) {
            fputs(read_err == STDIN_TOO_LARGE
                      ? "brume-glyph: input too large\n"
                      : "brume-glyph: failed to read stdin\n",
                  stderr);
            return 1;
        }
        char *valid = g_utf8_make_valid(raw, (gssize)text_len);
        free(raw);
        if (!valid) return 1;
        size_t vlen = strlen(valid);
        if (s1 > vlen) s1 = vlen;
        if (s2 > vlen) s2 = vlen;
        if (s2 < s1) s2 = s1;
        while (s1 > 0 && ((unsigned char)valid[s1] & 0xC0) == 0x80) s1--;
        while (s2 < vlen && ((unsigned char)valid[s2] & 0xC0) == 0x80) s2++;
        seg[0] = g_strndup(valid, s1);
        seg[1] = g_strndup(valid + s1, s2 - s1);
        seg[2] = g_strndup(valid + s2, vlen - s2);
        g_free(valid);
        if (!seg[0] || !seg[1] || !seg[2]) {
            for (int i = 0; i < 3; i++) g_free(seg[i]);
            return 1;
        }
    }

    size_t l1 = strlen(seg[0]);
    size_t l2 = strlen(seg[1]);
    size_t l3 = strlen(seg[2]);
    size_t tot = l1 + l2 + l3;
    if (tot > (size_t)MAX_TEXT_BYTES) {
        fputs("brume-glyph: input too large\n", stderr);
        for (int i = 0; i < 3; i++) g_free(seg[i]);
        return 1;
    }

    char *full = malloc(tot + 1);
    if (!full) {
        for (int i = 0; i < 3; i++) g_free(seg[i]);
        return 1;
    }
    memcpy(full, seg[0], l1);
    memcpy(full + l1, seg[1], l2);
    memcpy(full + l1 + l2, seg[2], l3);
    full[tot] = '\0';

    cairo_surface_t *surf = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, w, h);
    if (!surf || cairo_surface_status(surf) != CAIRO_STATUS_SUCCESS) {
        if (surf) cairo_surface_destroy(surf);
        free(full);
        for (int i = 0; i < 3; i++) g_free(seg[i]);
        return 1;
    }
    cairo_t *cr = cairo_create(surf);
    if (!cr || cairo_status(cr) != CAIRO_STATUS_SUCCESS) {
        if (cr) cairo_destroy(cr);
        cairo_surface_destroy(surf);
        free(full);
        for (int i = 0; i < 3; i++) g_free(seg[i]);
        return 1;
    }
    cairo_set_operator(cr, CAIRO_OPERATOR_CLEAR);
    cairo_paint(cr);
    cairo_set_operator(cr, CAIRO_OPERATOR_OVER);

    PangoLayout *ly = pango_cairo_create_layout(cr);
    if (!ly) {
        cairo_destroy(cr);
        cairo_surface_destroy(surf);
        free(full);
        for (int i = 0; i < 3; i++) g_free(seg[i]);
        return 1;
    }
    pango_layout_set_text(ly, full, (int)tot);
    pango_layout_set_auto_dir(ly, TRUE);

    int margin_x = (w >= 60) ? 10 : ((w >= 24) ? 4 : 1);
    int margin_y = (h >= 40) ? 4 : ((h >= 16) ? 2 : 1);
    int avail_w = w - margin_x * 2;
    int avail_h = h - margin_y * 2;
    if (avail_w < 1) { margin_x = 0; avail_w = w; }
    if (avail_h < 1) { margin_y = 0; avail_h = h; }

    pango_layout_set_wrap(ly, PANGO_WRAP_WORD_CHAR);
    pango_layout_set_alignment(ly, PANGO_ALIGN_CENTER);

    const int base_sz = 44;
    PangoFontDescription *fd = pango_font_description_new();
    if (!fd) {
        g_object_unref(ly);
        cairo_destroy(cr);
        cairo_surface_destroy(surf);
        free(full);
        for (int i = 0; i < 3; i++) g_free(seg[i]);
        return 1;
    }
    pango_font_description_set_family(fd, "Sans");
    pango_font_description_set_weight(fd, PANGO_WEIGHT_BOLD);
    pango_font_description_set_size(fd, base_sz * PANGO_SCALE);
    pango_layout_set_font_description(ly, fd);
    pango_font_description_free(fd);

    // Keep the font fixed at base_sz and vary the layout width instead of
    // rebuilding scaled fonts for every candidate size; render the final
    // layout with cairo_scale so effective font size equals best_sz.
    // Binary-search the largest fitting size (few layouts instead of 42).
    double bx0 = 0.0, by0 = 0.0, bx1 = 0.0, by1 = 0.0;
    int best_sz = 3;
    int lo = 3, hi = base_sz;
    while (lo <= hi) {
        int sz = lo + (hi - lo) / 2;
        int lw = (int)(((long long)avail_w * base_sz + sz - 1) / sz);
        if (lw < 1) lw = 1;
        pango_layout_set_width(ly, lw * PANGO_SCALE);
        layout_bounds(ly, &bx0, &by0, &bx1, &by1);
        double eff_w = (bx1 - bx0) * (double)sz / (double)base_sz;
        double eff_h = (by1 - by0) * (double)sz / (double)base_sz;
        if (eff_w <= (double)avail_w && eff_h <= (double)avail_h) {
            best_sz = sz;
            lo = sz + 1;
        } else {
            hi = sz - 1;
        }
    }
    {
        int lw = (int)(((long long)avail_w * base_sz + best_sz - 1) / best_sz);
        if (lw < 1) lw = 1;
        pango_layout_set_width(ly, lw * PANGO_SCALE);
        layout_bounds(ly, &bx0, &by0, &bx1, &by1);
    }

    PangoAttrList *attrs = pango_attr_list_new();
    if (attrs) {
        if (l1 > 0) pango_attr_list_insert(attrs, mk_fg(c1, 0, (guint)l1));
        if (l2 > 0) pango_attr_list_insert(attrs, mk_fg(c2, (guint)l1, (guint)(l1 + l2)));
        if (l3 > 0) pango_attr_list_insert(attrs, mk_fg(c3, (guint)(l1 + l2), (guint)tot));
        pango_layout_set_attributes(ly, attrs);
        pango_attr_list_unref(attrs);
    }

    double box_w = bx1 - bx0;
    double box_h = by1 - by0;
    double scale = (double)best_sz / (double)base_sz;
    double eff_w = box_w * scale;
    double eff_h = box_h * scale;
    double fit = 1.0;
    if (eff_w > (double)avail_w && eff_w > 0.0) {
        double f = (double)avail_w / eff_w;
        if (f < fit) fit = f;
    }
    if (eff_h > (double)avail_h && eff_h > 0.0) {
        double f = (double)avail_h / eff_h;
        if (f < fit) fit = f;
    }
    scale *= fit;

    double cx = (bx0 + bx1) * 0.5;
    double cy = (by0 + by1) * 0.5;
    cairo_save(cr);
    cairo_translate(cr, (double)w * 0.5, (double)h * 0.5);
    cairo_scale(cr, scale, scale);
    cairo_translate(cr, -cx, -cy);
    cairo_move_to(cr, 0.0, 0.0);
    pango_cairo_show_layout(cr, ly);
    cairo_restore(cr);

    cairo_surface_flush(surf);
    int rc = 0;
    if (cairo_status(cr) != CAIRO_STATUS_SUCCESS ||
        cairo_surface_status(surf) != CAIRO_STATUS_SUCCESS) rc = 1;
    unsigned char *src = cairo_image_surface_get_data(surf);
    int stride = cairo_image_surface_get_stride(surf);
    size_t out_sz = (size_t)w * (size_t)h * 4;
    uint8_t *out = rc == 0 ? malloc(out_sz) : NULL;
    if (out && src) {
        for (int y = 0; y < h; y++) {
            const uint8_t *row = src + (size_t)y * (size_t)stride;
            uint8_t *dst = out + (size_t)y * (size_t)w * 4;
            for (int x = 0; x < w; x++) {
#if G_BYTE_ORDER == G_BIG_ENDIAN
                uint8_t a = row[x * 4 + 0];
                uint8_t r = row[x * 4 + 1];
                uint8_t g = row[x * 4 + 2];
                uint8_t b = row[x * 4 + 3];
#else
                uint8_t b = row[x * 4 + 0];
                uint8_t g = row[x * 4 + 1];
                uint8_t r = row[x * 4 + 2];
                uint8_t a = row[x * 4 + 3];
#endif
                if (a > 0 && a < 255) {
                    unsigned int half = (unsigned int)a / 2u;
                    unsigned int rr = ((unsigned int)r * 255u + half) / a;
                    unsigned int gg = ((unsigned int)g * 255u + half) / a;
                    unsigned int bb = ((unsigned int)b * 255u + half) / a;
                    r = rr > 255u ? 255 : (uint8_t)rr;
                    g = gg > 255u ? 255 : (uint8_t)gg;
                    b = bb > 255u ? 255 : (uint8_t)bb;
                }
                dst[x * 4 + 0] = r;
                dst[x * 4 + 1] = g;
                dst[x * 4 + 2] = b;
                dst[x * 4 + 3] = a;
            }
        }
        if (!write_all(out, out_sz)) rc = 1;
        free(out);
    } else {
        free(out);
        rc = 1;
    }

    g_object_unref(ly);
    cairo_destroy(cr);
    cairo_surface_destroy(surf);
    free(full);
    for (int i = 0; i < 3; i++) g_free(seg[i]);
    return rc;
}

#include "language.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void language_load(loader_t *L, serce_language *l) {
    l->embed = need(L, "lang.embed", 2, 2 + 2 * LANGUAGE_CHARS, LANGUAGE_DIM, 0);
    for (int i = 0; i < LANGUAGE_LAYERS; i++) {
        char name[32];
        snprintf(name, sizeof name, "lang.blk.%d", i);
        get_enc_block(L, &l->blk[i], name, LANGUAGE_DIM, 7, 3 * LANGUAGE_DIM);
    }
    get_norm(L, &l->norm, "lang.norm", LANGUAGE_DIM);
    get_linear(L, &l->head, "lang.head", LANGUAGE_DIM, 2);
}

/* language.py's IDS: capitals follow the small letters, with I as the capital of dotless i, and every digit is 0. */
static int char_id(uint32_t c) {
    static const uint32_t chars[LANGUAGE_CHARS] = {
        ' ', 'a', 'b', 'c', 0xE7, 'd', 'e', 'f', 'g', 0x11F, 'h', 0x131, 'i', 'j', 'k', 'l', 'm', 'n', 'o', 0xF6, 'p',
        'q', 'r', 's', 0x15F, 't', 'u', 0xFC, 'v', 'w', 'x', 'y', 'z', '0', '\'', '.', ',', '!', '?', ':', ';', '-', '"'};
    static const uint32_t same[][2] = {{0xE2, 'a'}, {0xEE, 'i'}, {0xFB, 'u'}, {0xC2, 'A'}, {0xCE, 0x130}, {0xDB, 'U'}};
    static const uint32_t capitals[][2] = {{'I', 0x131}, {0x130, 'i'}, {0xC7, 0xE7}, {0x11E, 0x11F}, {0xD6, 0xF6}, {0x15E, 0x15F}, {0xDC, 0xFC}};
    if (c >= '0' && c <= '9') c = '0';
    for (size_t i = 0; i < sizeof same / sizeof *same; i++)
        if (c == same[i][0]) c = same[i][1];
    int capital = 0;
    for (size_t i = 0; i < sizeof capitals / sizeof *capitals && !capital; i++)
        if (c == capitals[i][0]) c = capitals[i][1], capital = 1;
    if (!capital && c >= 'A' && c <= 'Z') c += 'a' - 'A', capital = 1;
    for (int i = 0; i < LANGUAGE_CHARS; i++)
        if (c == chars[i]) return 2 + i + capital * LANGUAGE_CHARS;
    return 1;
}

/* language.py's windows(): cut after the last sentence that fits, else after the last space */
static size_t window_end(const uint32_t *s, size_t start, size_t n) {
    if (n - start <= LANGUAGE_WINDOW) return n;
    size_t space = 0;
    for (size_t i = start + LANGUAGE_WINDOW; i-- > start;) {
        if (s[i] != ' ') continue;
        if (!space) space = i + 1;
        if (i > start && (s[i - 1] == '.' || s[i - 1] == '!' || s[i - 1] == '?' || s[i - 1] == 0x2026)) return i + 1;
    }
    return space ? space : start + LANGUAGE_WINDOW;
}

int language_tag(const serce_language *l, const uint32_t *text, size_t n, float (*score)[2]) {
    enum { D = LANGUAGE_DIM, W = LANGUAGE_WINDOW };
    float *buf = malloc(sizeof(float) * W * (10 * D + 1));
    if (!buf) return -1;
    float *x = buf + W;
    scratch_t s = {.scores = buf, .h = x + W * D, .qkv = x + 2 * W * D, .att = x + 5 * W * D, .big = x + 6 * W * D, .tmp = x + 9 * W * D};
    for (size_t start = 0, end; start < n; start = end) {
        end = window_end(text, start, n);
        const int T = (int)(end - start);
        for (int t = 0; t < T; t++) memcpy(x + t * D, l->embed + char_id(text[start + t]) * D, sizeof(float) * D);
        for (int i = 0; i < LANGUAGE_LAYERS; i++) enc_block(&l->blk[i], x, T, 4, &s);
        layer_norm(&l->norm, x, T, x);
        linear(&l->head, x, T, score[start]);
    }
    free(buf);
    return 0;
}

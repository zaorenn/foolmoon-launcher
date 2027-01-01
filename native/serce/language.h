/* The network of language.py: which characters of a text are English, and which Turkish letter a plain one stands for. */
#ifndef SERCE_LANGUAGE_H
#define SERCE_LANGUAGE_H

#include "nn.h"

enum { LANGUAGE_DIM = 96, LANGUAGE_LAYERS = 4, LANGUAGE_WINDOW = 256, LANGUAGE_CHARS = 43 };

typedef struct serce_language {
    const float *embed; /* pad, unknown, LANGUAGE_CHARS characters and their capitals */
    enc_block_t blk[LANGUAGE_LAYERS];
    norm_t norm;
    linear_t head;
} serce_language;

void language_load(loader_t *L, serce_language *l);

/* score[i][0] > 0: character i is English; score[i][1] > 0: its Turkish letter is the marked one (dotless for i and I).
 * Returns -1 when out of memory. */
int language_tag(const serce_language *l, const uint32_t *text, size_t n, float (*score)[2]);

#endif

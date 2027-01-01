/* serce.exe <serce.weights> <voice> <speed>: the text on its input is spoken to its output, 24 kHz 16-bit mono without a header. */
#include <fcntl.h>
#include <io.h>
#include <stdio.h>
#include <stdlib.h>

#include "engine.h"

int main(int argc, char **argv) {
    char err[300] = "", text[16384];
    if (argc < 4) return 2;
    _setmode(_fileno(stdin), _O_BINARY);
    _setmode(_fileno(stdout), _O_BINARY);
    text[fread(text, 1, sizeof text - 1, stdin)] = 0;
    serce_engine *e = serce_engine_open(argv[1], NULL, err, sizeof err);
    if (!e) return fprintf(stderr, "%s\n", err), 1;
    const serce_voice *v = serce_voice_find(e, argv[2]);
    if (!v) v = e->voices;
    uint64_t rng = 7;
    serce_speech s;
    int r = 0;
    if (serce_speech_start(&s, e->model, v->emb, v->n_ref, text, atof(argv[3]), SERCE_MAX_CHARS, &rng)) {
        float *pcm;
        size_t n;
        while ((r = serce_speech_next(&s, &pcm, &n)) == 1) {
            int16_t *out = malloc(n * sizeof *out + 1);
            if (out) serce_to_s16(pcm, n, out), fwrite(out, sizeof *out, n, stdout);
            free(out);
            free(pcm);
        }
        serce_speech_end(&s);
    }
    serce_engine_close(e);
    return r < 0;
}

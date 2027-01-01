/* Text in, speech out: voices, the per-chunk speak loop and its post-processing (infer.py's load_speaker, speak,
 * tidy_chunk and PAUSE_SEC). Shared by the CLI and the server. */
#ifndef SERCE_ENGINE_H
#define SERCE_ENGINE_H

#include <stddef.h>
#include <stdint.h>

#include "model.h"
#include "text.h"

#define SERCE_MAX_CHARS 140 /* characters per synthesized chunk */

typedef struct {
    char name[64];
    float *emb; /* speaker embedding (unit length), then n_ref reference tokens of SERCE_REF_DIM */
    int n_ref;
} serce_voice;

typedef struct {
    serce_model *model;
    serce_voice *voices; /* voices[0] is "default" */
    size_t n_voices;
} serce_engine;

/* Loads the weights, the default voice (voices/default.bin, ref_speaker.bin, voices/woman-1.bin, or first voice
 * found) and every <name>.bin / <name>.f32 in voices_dir (default: <weights dir>/voices). NULL on failure. */
serce_engine *serce_engine_open(const char *weights, const char *voices_dir, char *err, size_t errlen);
void serce_engine_close(serce_engine *e);
const serce_voice *serce_voice_find(const serce_engine *e, const char *name);
/* Reads a voice file: 256 float32 (the speaker embedding, L2-normalized here), then any number of reference tokens of
 * 96 float32 (infer.py --save-voice). Returns malloc'd values, NULL if it is not one. */
float *serce_voice_load(const char *path, int *n_ref);

/* One request: text split into chunks, synthesized one at a time. */
typedef struct {
    const serce_model *model;
    const float *spk; /* a voice's emb and n_ref */
    int n_ref;
    double speed;
    uint64_t *rng; /* noise-phase state; NULL = deterministic (tests) */
    serce_text *chunks;
    size_t n_chunks, next;
    size_t input_tokens, samples; /* totals so far: token ids synthesized, samples returned */
} serce_speech;

/* Splits text into chunks (normalized, at most max_chars each). Returns the chunk count; 0 = nothing to speak. */
size_t serce_speech_start(serce_speech *s, const serce_model *m, const float *spk, int n_ref, const char *text, double speed,
                          size_t max_chars, uint64_t *rng);
/* Synthesizes the next chunk into *pcm (malloc'd, *n samples): tidied speech, then the pause after it (none after
 * the last chunk). Returns 1 with audio, 0 when all chunks are done, -1 on error. */
int serce_speech_next(serce_speech *s, float **pcm, size_t *n);
void serce_speech_end(serce_speech *s);

/* tidy_chunk in place: trims edge silence, sets speech RMS to 0.1, peaks <= 0.95, 5 ms fades. Returns the new length. */
size_t serce_tidy(float *wav, size_t n);
/* Silence after a chunk ending in code point last, at the given speed (PAUSE_SEC). */
size_t serce_pause_samples(uint32_t last, double speed);
/* float -> s16, truncated as numpy's astype("<i2") does (after clipping to the int16 range). */
void serce_to_s16(const float *x, size_t n, int16_t *out);

#endif

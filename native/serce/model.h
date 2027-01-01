/* Serce inference in plain C: text tokens + speaker embedding -> 24 kHz waveform.
 * A port of main.py's Serce.forward_inference (v5.2 vocoder) running on weights from tools/export_weights.py. */
#ifndef SERCE_MODEL_H
#define SERCE_MODEL_H

#include <stddef.h>
#include <stdint.h>

#define SERCE_SR 24000
#define SERCE_HOP 300
#define SERCE_SPK_DIM 256
#define SERCE_REF_DIM 96 /* a reference token of a bilingual model's voice */

typedef struct serce_model serce_model;

/* Loads a weight file; NULL on failure with a message in err. */
serce_model *serce_load(const char *path, char *err, size_t errlen);
void serce_free(serce_model *m);
const struct serce_lexicon *serce_model_lexicon(const serce_model *m);

int serce_bilingual(const serce_model *m);

/* Optional intermediate outputs for the parity test; each is malloc'd by serce_synth and owned by the caller. */
typedef struct {
    float *enc;     /* n_tok x 96 */
    int *durs;      /* n_tok */
    float *latents; /* frames x 120 */
    float *voc_o;   /* frames x 146 */
    float *mel;     /* frames x 80, bilingual models */
    int frames;
} serce_debug;

/* Synthesizes one chunk of token ids (with <bos>/<eos>). spk: unit-length 256-d speaker embedding, followed by n_ref
 * reference tokens of SERCE_REF_DIM (bilingual models; others ignore them). dur_scale: 1/speed.
 * rng: random generator state, advanced; NULL uses no randomness (deterministic, for tests).
 * On success returns 0 and a malloc'd waveform in *wav (*n_out samples). Thread-safe: the model is read-only. */
int serce_synth(const serce_model *m, const int *tokens, int n_tok, const float *spk, int n_ref, float dur_scale, uint64_t *rng,
                float **wav, int *n_out, serce_debug *dbg);

/* The flow predictors sample each chunk's pitch, and in bilingual models its rhythm, at these temperatures: 0 = the
 * deterministic path; with rng NULL they are always deterministic. Defaults: pitch 1 (bilingual 0.75), rhythm 0.6. Set them
 * before synthesizing, since the model is otherwise read-only. They return 1 if the weights include that predictor. */
int serce_set_pitch_temp(serce_model *m, float temp);
int serce_set_rhythm_temp(serce_model *m, float temp);
int serce_set_steady_switches(serce_model *m, int enabled);
int serce_set_word_gap(serce_model *m, int milliseconds);

/* The vocoder's DSP alone: head output o (F x 146, as serce_debug.voc_o) -> (F - 1) * hop samples into wav. */
int serce_vocode(const serce_model *m, const float *o, int F, uint64_t *rng, float *wav);

/* Learned text-normalization context tagger (text_norm.py export, SERCEW01 weights). */
typedef struct serce_tn serce_tn;
serce_tn *serce_tn_load(const char *path, char *err, size_t errlen);
void serce_tn_free(serce_tn *tn);
int serce_tn_score(const serce_tn *tn, const int *char_ids, int T, const int *starts, const int *ends, int n_spans,
                   float *logits_out);

#endif

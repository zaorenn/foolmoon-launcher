/* The bilingual model's speech generator and last stage (mel_flow.py's MelFlow, refiner.py's Refiner). Used by model.c. */
#ifndef SERCE_GENERATOR_H
#define SERCE_GENERATOR_H

#include <fftw3.h>

#include "model.h"
#include "nn.h"

#define MEL 80
#define LAT 120 /* latents and decoder input */
#define GEN 124
#define GEN_BLOCKS 5
#define GEN_LOOKS 2 /* blocks 1 and 3 attend to the reference first */
#define GEN_ATT 64
#define SPK_BN_BI 96

typedef struct {
    int present;
    const float *mean, *std, *freq; /* of the log mels; time embedding */
    const float *none;              /* the token for "no reference" */
    linear_t inp, time1, time2, spk, cond1, cond2, out;
    norm_t norm;
    struct { const float *mod; dwconv_t dw; linear_t pw1, pw2; } blk[GEN_BLOCKS];
    struct { norm_t norm; linear_t q, k, v, out; } look[GEN_LOOKS];
} mel_flow_t;

void mel_flow_load(loader_t *L, mel_flow_t *g);
/* Averaged latents and decoder input (F x LAT each), speaker vector, reference tokens -> log mels (F x MEL). rng NULL
 * starts from zeros instead of noise. 0 on success. */
int mel_flow_sample(const mel_flow_t *g, const float *lat, const float *dec, const float *bn, const float *ref, int n_ref, int F,
                    uint64_t *rng, float *mel);

#define REF_FFT 600
#define REF_BINS (REF_FFT / 2 + 1)
#define REF_ENV 128
#define REF_APER 16
#define REF_FEAT 96 /* the vocoder trunk's width */
#define REF_SPREAD 64
#define REF_MAPS 6
#define REF_IN (7 + REF_MAPS)
#define REF_CH 32
#define REF_DEEP 64
#define REF_LOW ((REF_BINS + 1) / 2) /* bins at half resolution */
#define REF_MID 6

typedef struct {
    const float *w, *b;
    int kt, kf, in, out;
    int q_mode;         /* 0=FP32, 1=q_low (single kf*in x out), 2=q_tap[kf] */
    linear_t q_low;
    linear_t q_tap[4];
} conv2_t; /* w: (kt, kf, in, out) */
typedef struct { const float *g, *b; } frame_norm_t;
typedef struct { const float *dw, *gamma; frame_norm_t norm; linear_t up, down; int ch; } ref_block_t; /* dw: (7, 7, ch) */
typedef struct { int idx[REF_BINS][2]; float w[REF_BINS][2]; } taps_t; /* two bands per bin */

typedef struct {
    int present;
    linear_t cond;
    conv2_t inp, low, high, out;
    frame_norm_t inp_norm, mid_norm, out_norm;
    ref_block_t enc, mid[REF_MID], dec;
    taps_t interp, spread;
    const float *minphase; /* (REF_ENV, REF_BINS) */
    float win[REF_FFT];    /* square root of a Hann window */
    fftwf_plan fwd, inv;
} refiner_t;

void refiner_load(loader_t *L, refiner_t *r);
int refiner_plan(refiner_t *r); /* not thread-safe, so at load time; 0 on success */
void refiner_free(refiner_t *r);
/* Vocoder trunk features (F x REF_FEAT), its head output (F x (REF_ENV + 2 + REF_APER)) and its pulse train (as from
 * harmonic_source, n_fft src_fft) -> (F - 1) * SERCE_HOP samples. rng NULL: no noise. 0 on success. */
int refiner_run(const refiner_t *r, const float *feat, const float *o, const float *src, int src_fft, int F, uint64_t *rng, float *wav);

#define WH_MEL_DIM 64
#define WH_MEL_BLOCKS 2
#define WH_CH 32
#define WH_DEEP 96
#define WH_MID 6
#define WH_BANDS 64
#define WH_MAPS 6
#define WH_IN (7 + WH_MAPS)
#define WH_HARM 32

typedef struct {
    int present;
    const float *prior_s, *prior_b;
    taps_t mel_to_lin, spread;
    conv_t mel_inp;
    norm_t mel_norm0, mel_norm;
    struct { dwconv_t dw; norm_t norm; linear_t pw1, pw2; const float *gamma; } mel_blk[WH_MEL_BLOCKS];
    linear_t f0_head, cond;
    conv2_t inp, low, high, out;
    frame_norm_t inp_norm, mid_norm, out_norm;
    ref_block_t enc, mid[WH_MID], dec;
    float win[REF_FFT];
    fftwf_plan fwd, inv;
} wavehax_t;

void wavehax_load(loader_t *L, wavehax_t *w);
int wavehax_plan(wavehax_t *w); /* not thread-safe, so at load time; 0 on success */
void wavehax_free(wavehax_t *w);
/* Log mels (F x MEL) -> (F - 1) * SERCE_HOP samples. rng NULL: no noise. 0 on success. */
int wavehax_run(const wavehax_t *w, const float *mel, int F, uint64_t *rng, float *wav);

#endif

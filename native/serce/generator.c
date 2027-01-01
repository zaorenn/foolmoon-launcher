#include "generator.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

/* ---------------------------------------------------------------- mel_flow.py: MelFlow */

#define STEPS 8
#define SOUND_TEMP 0.25f
#define GUIDANCE 1.6f
#define TIME 32 /* sine and cosine each */
#define HEADS 4
#define HD (GEN_ATT / HEADS)

void mel_flow_load(loader_t *L, mel_flow_t *g) {
    if (L->failed || !has_tensor(L, "mel.inp.w")) return;
    g->present = 1;
    g->mean = need(L, "mel.mean", 1, MEL, 0, 0);
    g->std = need(L, "mel.std", 1, MEL, 0, 0);
    g->freq = need(L, "mel.freq", 1, TIME, 0, 0);
    g->none = need(L, "mel.none", 2, 1, SERCE_REF_DIM, 0);
    get_linear(L, &g->inp, "mel.inp", MEL + 2 * LAT, GEN);
    get_linear(L, &g->time1, "mel.time1", 2 * TIME, GEN);
    get_linear(L, &g->time2, "mel.time2", GEN, GEN);
    get_linear(L, &g->spk, "mel.spk", SPK_BN_BI, GEN);
    get_linear(L, &g->cond1, "mel.cond1", GEN, 64);
    get_linear(L, &g->cond2, "mel.cond2", 64, 3 * GEN);
    get_linear(L, &g->out, "mel.out", GEN, MEL);
    get_norm(L, &g->norm, "mel.norm", GEN);
    char p[64];
    for (int i = 0; i < GEN_BLOCKS; i++) {
#define P(s) (snprintf(p, sizeof p, "mel.blocks.%d." s, i), p)
        g->blk[i].mod = need(L, P("mod"), 2, 3, GEN, 0);
        get_dw(L, &g->blk[i].dw, P("dw"), 7, GEN);
        get_linear(L, &g->blk[i].pw1, P("pw1"), GEN, 3 * GEN);
        get_linear(L, &g->blk[i].pw2, P("pw2"), 3 * GEN, GEN);
#undef P
    }
    for (int i = 0; i < GEN_LOOKS; i++) {
#define P(s) (snprintf(p, sizeof p, "mel.look.%d." s, 2 * i + 1), p)
        get_norm(L, &g->look[i].norm, P("norm"), GEN);
        get_linear(L, &g->look[i].q, P("q"), GEN, GEN_ATT);
        get_linear(L, &g->look[i].k, P("k"), SERCE_REF_DIM, GEN_ATT);
        get_linear(L, &g->look[i].v, P("v"), SERCE_REF_DIM, GEN_ATT);
        get_linear(L, &g->look[i].out, P("out"), GEN_ATT, GEN);
#undef P
    }
}

/* What stays the same over the sampling steps: the projected conditions and the reference's keys and values. */
typedef struct {
    const float *spk; /* GEN */
    const float *in;  /* F x GEN, or one row when the conditions are absent */
    int rows, n_ref;
    float *k[GEN_LOOKS], *v[GEN_LOOKS]; /* from keys_values */
} given_t;

/* The reference's keys and values for one attention layer, by head: k (HEADS x HD x n), v (HEADS x n x HD). */
static int keys_values(const linear_t *key, const linear_t *value, const float *ref, int n, float *k, float *v) {
    float *row = malloc(sizeof(float) * n * GEN_ATT * 2), *val = row + (size_t)n * GEN_ATT;
    if (!row) return -1;
    linear(key, ref, n, row);
    linear(value, ref, n, val);
    for (int h = 0; h < HEADS; h++)
        for (int j = 0; j < n; j++)
            for (int d = 0; d < HD; d++) {
                k[(h * HD + d) * n + j] = row[j * GEN_ATT + h * HD + d];
                v[(h * n + j) * HD + d] = val[j * GEN_ATT + h * HD + d];
            }
    free(row);
    if (n > 1) {
        for (int h = 0; h < HEADS; h++)
            if (pack_w_inplace(k + (size_t)h * HD * n, HD, n) != 0 ||
                pack_w_inplace(v + (size_t)h * n * HD, n, HD) != 0)
                return -1;
    }
    return 0;
}

/* Queries (F x GEN_ATT) over them -> F x GEN_ATT. scores: n floats. */
static void cross_attention(const float *q, const float *k, const float *v, int F, int n, float *out, float *scores) {
    if (n == 1) {
        for (int t = 0; t < F; t++) memcpy(out + (size_t)t * GEN_ATT, v, sizeof(float) * GEN_ATT);
        return;
    }
    const float scale = 1.0f / sqrtf((float)HD);
#ifdef SERCE_SCALAR_KERNEL
    enum { C_BLK = 40 };
#else
    enum { C_BLK = 48 };
#endif
    float *S = malloc(sizeof(float) * C_BLK * (size_t)n);
    if (S) {
        float qh[C_BLK * HD], oh[C_BLK * HD];
        for (int t0 = 0; t0 < F; t0 += C_BLK) {
            const int rows = F - t0 < C_BLK ? F - t0 : C_BLK;
            for (int h = 0; h < HEADS; h++) {
                for (int r = 0; r < rows; r++)
                    memcpy(qh + r * HD, q + (size_t)(t0 + r) * GEN_ATT + h * HD, sizeof(float) * HD);
                linear_packed_zero(k + (size_t)h * HD * n, HD, 0, HD, n, qh, rows, S);
                for (int r = 0; r < rows; r++) {
                    float *sr = S + (size_t)r * n;
#ifdef SERCE_SCALAR_KERNEL
                    float best = -INFINITY, sum = 0.0f;
                    for (int j = 0; j < n; j++) best = best > sr[j] ? best : sr[j];
                    for (int j = 0; j < n; j++) sum += (sr[j] = expf_nn((sr[j] - best) * scale));
                    const float inv_sum = 1.0f / sum;
#else
                    const float best = max_f32(sr, n);
                    for (int j = 0; j < n; j++) sr[j] = expf_neg_nn((sr[j] - best) * scale);
                    const float inv_sum = 1.0f / sum_f32(sr, n);
#endif
                    for (int j = 0; j < n; j++) sr[j] *= inv_sum;
                }
                linear_packed_zero(v + (size_t)h * n * HD, n, 0, n, HD, S, rows, oh);
                for (int r = 0; r < rows; r++)
                    memcpy(out + (size_t)(t0 + r) * GEN_ATT + h * HD, oh + r * HD, sizeof(float) * HD);
            }
        }
        free(S);
        return;
    }
    for (int t = 0; t < F; t++)
        for (int h = 0; h < HEADS; h++, q += HD, out += HD) {
            linear_packed_zero(k + (size_t)h * HD * n, HD, 0, HD, n, q, 1, scores);
#ifdef SERCE_SCALAR_KERNEL
            float best = -INFINITY, sum = 0.0f;
            for (int j = 0; j < n; j++) best = best > scores[j] ? best : scores[j];
            for (int j = 0; j < n; j++) sum += (scores[j] = expf_nn((scores[j] - best) * scale));
            const float inv_sum = 1.0f / sum;
#else
            const float best = max_f32(scores, n);
            for (int j = 0; j < n; j++) scores[j] = expf_neg_nn((scores[j] - best) * scale);
            const float inv_sum = 1.0f / sum_f32(scores, n);
#endif
            for (int j = 0; j < n; j++) scores[j] *= inv_sum;
            linear_packed_zero(v + (size_t)h * n * HD, n, 0, n, HD, scores, 1, out);
        }
}

/* MelFlow.forward: velocity of the normalized mels x (F x MEL) at time t. h, d, big: F x GEN, F x GEN, F x 3 GEN. */
static void velocity(const mel_flow_t *g, const float *x, float t, const given_t *c, int F, float *h, float *d, float *big, float *scores,
                     float *out) {
    float e[2 * TIME], a[GEN], b[GEN], low[64], mod[3 * GEN];
    for (int i = 0; i < TIME; i++) e[i] = sinf(t * g->freq[i] * 1000.0f), e[TIME + i] = cosf(t * g->freq[i] * 1000.0f);
    linear(&g->time1, e, 1, a);
    for (int i = 0; i < GEN; i++) a[i] = silu(a[i]);
    linear(&g->time2, a, 1, b);
    for (int i = 0; i < GEN; i++) b[i] = silu(b[i] + c->spk[i]);
    linear(&g->cond1, b, 1, low);
    linear(&g->cond2, low, 1, mod);
    for (int f = 0; f < F; f++) memcpy(h + (size_t)f * GEN, c->in + (c->rows > 1 ? (size_t)f * GEN : 0), sizeof(float) * GEN);
    linear_add_slice(&g->inp, 0, MEL, x, F, h);
    for (int i = 0; i < GEN_BLOCKS; i++) {
        const int l = i / 2;
        if (i % 2) {
            layer_norm(&g->look[l].norm, h, F, d);
            linear(&g->look[l].q, d, F, big);
            cross_attention(big, c->k[l], c->v[l], F, c->n_ref, d, scores);
            linear(&g->look[l].out, d, F, big);
            add(h, big, (size_t)F * GEN);
        }
        const int dilation = 1 << i % 3;
        float scale[GEN], shift[GEN], gate[GEN];
        for (int k = 0; k < GEN; k++) {
            scale[k] = mod[k] + g->blk[i].mod[k];
            shift[k] = mod[GEN + k] + g->blk[i].mod[GEN + k];
            gate[k] = mod[2 * GEN + k] + g->blk[i].mod[2 * GEN + k];
        }
        dwconv_dil(&g->blk[i].dw, h, F, 3 * dilation, dilation, d);
        adaln_norm(d, F, GEN, shift, scale, d);
        linear(&g->blk[i].pw1, d, F, big);
        gelu_fast(big, (size_t)F * 3 * GEN);
        linear(&g->blk[i].pw2, big, F, d);
        add_gated_rows(h, h, d, gate, F, GEN);
    }
    layer_norm(&g->norm, h, F, h);
    linear(&g->out, h, F, out);
}

int mel_flow_sample(const mel_flow_t *g, const float *lat, const float *dec, const float *bn, const float *ref, int n_ref, int F,
                    uint64_t *rng, float *mel) {
    if (n_ref < 1) ref = g->none, n_ref = 1;
    const size_t frames = (size_t)F * GEN, tokens = (size_t)n_ref * GEN_ATT;
    float *in = malloc(sizeof(float) * frames), *h = malloc(sizeof(float) * frames), *d = malloc(sizeof(float) * frames);
    float *big = malloc(sizeof(float) * frames * 3), *kv = malloc(sizeof(float) * (tokens + GEN_ATT) * 2 * GEN_LOOKS);
    float *v = malloc(sizeof(float) * F * MEL * 2), *scores = malloc(sizeof(float) * n_ref);
    int rc = -1;
    if (!in || !h || !d || !big || !kv || !v || !scores) goto done;
    float spk[GEN], silent[SPK_BN_BI] = {0}, no_spk[GEN];
    linear(&g->spk, bn, 1, spk);
    linear(&g->spk, silent, 1, no_spk);
    for (int f = 0; f < F; f++) memcpy(in + (size_t)f * GEN, g->inp.b, sizeof(float) * GEN);
    linear_add_slice(&g->inp, MEL, LAT, lat, F, in);
    linear_add_slice(&g->inp, MEL + LAT, LAT, dec, F, in);
    given_t full = {.spk = spk, .in = in, .rows = F, .n_ref = n_ref}, none = {.spk = no_spk, .in = g->inp.b, .rows = 1, .n_ref = 1};
    for (int l = 0; l < GEN_LOOKS; l++) {
        float *p = kv + l * 2 * (tokens + GEN_ATT);
        full.k[l] = p, full.v[l] = p + tokens, none.k[l] = p + 2 * tokens, none.v[l] = p + 2 * tokens + GEN_ATT;
        if (keys_values(&g->look[l].k, &g->look[l].v, ref, n_ref, full.k[l], full.v[l])) goto done;
        if (keys_values(&g->look[l].k, &g->look[l].v, g->none, 1, none.k[l], none.v[l])) goto done;
    }
    for (size_t i = 0; i < (size_t)F * MEL; i++) mel[i] = rng ? SOUND_TEMP * gauss(rng) : 0.0f;
    for (int s = 0; s < STEPS; s++) {
        const float t = 1.0f - cosf((float)(M_PI / 2) * s / STEPS), dt = 1.0f - cosf((float)(M_PI / 2) * (s + 1) / STEPS) - t;
        float *u = v + (size_t)F * MEL;
        velocity(g, mel, t, &full, F, h, d, big, scores, v);
        velocity(g, mel, t, &none, F, h, d, big, scores, u);
        for (size_t i = 0; i < (size_t)F * MEL; i++) mel[i] += dt * (v[i] + (GUIDANCE - 1.0f) * (v[i] - u[i]));
    }
    for (int f = 0; f < F; f++)
        for (int k = 0; k < MEL; k++) mel[f * MEL + k] = mel[f * MEL + k] * g->std[k] + g->mean[k];
    rc = 0;
done:
    free(in), free(h), free(d), free(big), free(kv), free(v), free(scores);
    return rc;
}

/* ---------------------------------------------------------------- refiner.py: Refiner. Arrays are time x frequency x channels. */

static void get_conv2(loader_t *L, conv2_t *c, const char *p, int kt, int kf, int in, int out) {
    char n[96];
    memset(c, 0, sizeof *c);
    c->kt = kt, c->kf = kf, c->in = in, c->out = out;
    snprintf(n, sizeof n, "%s.w", p);
    uint32_t want[4] = {(uint32_t)kt, (uint32_t)kf, (uint32_t)in, (uint32_t)out};
    entry_t *e = find_entry(L, n, 4, want);
    if (!L->failed && e) {
        const int row_in = kt * kf * in;
        const int is_low = strcmp(p, "wh.low") == 0 && kt == 1;
        const int is_high = strcmp(p, "wh.high") == 0 && kt == 1 && kf <= 4;
        if (e->dtype == SERCE_DT_S8_COL || e->dtype == SERCE_DT_S6_COL) {
            const size_t cnt = (size_t)row_in * (size_t)out;
            const size_t data_bytes = e->dtype == SERCE_DT_S8_COL ? cnt : (cnt * 6 + 7) / 8;
            int8_t *wq = malloc(cnt);
            float *sw = malloc(sizeof(float) * (size_t)out);
            if (!wq || !sw) {
                free(wq);
                free(sw);
                snprintf(L->err, L->errlen, "out of memory");
                L->failed = 1;
            } else {
                if (e->dtype == SERCE_DT_S8_COL) memcpy(wq, e->raw, cnt);
                else serce_unpack_u6_to_s8(e->raw, cnt, wq);
                memcpy(sw, e->raw + data_bytes, sizeof(float) * (size_t)out);
                if (is_low) {
                    c->q_mode = 1;
                    serce_pack_q_matrix(L, wq, sw, row_in, out, e->dtype, &c->q_low);
                } else if (is_high) {
                    c->q_mode = 2;
                    for (int df = 0; df < kf; df++)
                        serce_pack_q_matrix(L, wq + (size_t)df * in * out, sw, in, out, e->dtype, &c->q_tap[df]);
                } else {
                    snprintf(L->err, L->errlen, "tensor %s cannot be quantized", n);
                    L->failed = 1;
                }
                free(wq);
                free(sw);
            }
        } else {
            float *w = entry_as_f32(L, e, n);
            const uint8_t qpol = L->quant_req && (is_low || is_high) ? serce_quant_policy(p, row_in, out, L->is_fast_tr) : SERCE_DT_FP32;
            if (!L->failed && w && qpol != SERCE_DT_FP32) {
                if (is_low) {
                    c->q_mode = 1;
                    serce_quantize_and_pack(L, w, row_in, out, qpol, &c->q_low);
                } else {
                    c->q_mode = 2;
                    for (int df = 0; df < kf; df++)
                        serce_quantize_and_pack(L, w + (size_t)df * in * out, in, out, qpol, &c->q_tap[df]);
                }
            } else if (!L->failed && w) {
                if (pack_w_inplace(w, row_in, out) != 0) {
                    snprintf(L->err, L->errlen, "out of memory");
                    L->failed = 1;
                }
                c->w = w;
            }
        }
    }
    snprintf(n, sizeof n, "%s.b", p);
    c->b = need(L, n, 1, out, 0, 0);
}

static void get_frame_norm(loader_t *L, frame_norm_t *x, const char *p, int ch) {
    char n[96];
    snprintf(n, sizeof n, "%s.g", p);
    x->g = need(L, n, 1, ch, 0, 0);
    snprintf(n, sizeof n, "%s.b", p);
    x->b = need(L, n, 1, ch, 0, 0);
}

#ifdef SERCE_SCALAR_KERNEL
static int pack_dw7_ch4_inplace(float *w, int ch) {
    if (ch < 4 || (ch & 3) != 0) return 0;
    float *tmp = malloc(sizeof(float) * 49 * (size_t)ch);
    if (!tmp) return -1;
    float *dst = tmp;
    for (int c = 0; c < ch; c += 4)
        for (int p = 0; p < 49; p++, dst += 4) memcpy(dst, w + (size_t)p * ch + c, 4 * sizeof(float));
    memcpy(w, tmp, sizeof(float) * 49 * (size_t)ch);
    free(tmp);
    return 0;
}
#else
static int pack_dw7_vec_inplace(float *w, int ch) {
    if (ch < SERCE_VEC_W || (ch % SERCE_VEC_W) != 0) return 0;
    float *tmp = malloc(sizeof(float) * 49 * (size_t)ch);
    if (!tmp) return -1;
    float *dst = tmp;
    for (int c = 0; c < ch; c += SERCE_VEC_W)
        for (int p = 0; p < 49; p++, dst += SERCE_VEC_W)
            memcpy(dst, w + (size_t)p * ch + c, SERCE_VEC_W * sizeof(float));
    memcpy(w, tmp, sizeof(float) * 49 * (size_t)ch);
    free(tmp);
    return 0;
}
#endif

static void get_block(loader_t *L, ref_block_t *b, const char *prefix, const char *name, int ch) {
    char p[96];
#define P(s) (snprintf(p, sizeof p, "%s.%s." s, prefix, name), p)
    b->ch = ch;
    float *dw = need(L, P("dw"), 3, 7, 7, ch);
#ifdef SERCE_SCALAR_KERNEL
    if (!L->failed && dw && pack_dw7_ch4_inplace(dw, ch) != 0) {
        snprintf(L->err, L->errlen, "out of memory");
        L->failed = 1;
    }
#else
    if (!L->failed && dw && pack_dw7_vec_inplace(dw, ch) != 0) {
        snprintf(L->err, L->errlen, "out of memory");
        L->failed = 1;
    }
#endif
    b->dw = dw;
    b->gamma = need(L, P("gamma"), 1, ch, 0, 0);
    get_frame_norm(L, &b->norm, P("norm"), ch);
    get_linear(L, &b->up, P("up"), ch, 2 * ch);
    get_linear(L, &b->down, P("down"), 2 * ch, ch);
#undef P
}

static void get_taps(loader_t *L, taps_t *x, const char *name, int bands) {
    memset(x, 0, sizeof *x);
    const float *w = need(L, name, 2, REF_BINS, bands, 0);
    for (int k = 0; w && k < REF_BINS; k++)
        for (int b = 0, n = 0; b < bands && n < 2; b++)
            if (w[k * bands + b] != 0.0f) x->idx[k][n] = b, x->w[k][n++] = w[k * bands + b];
}

static int fft_plan_pair(fftwf_plan *fwd, fftwf_plan *inv) {
    float *frame = fftwf_malloc(sizeof(float) * REF_FFT);
    fftwf_complex *spec = fftwf_malloc(sizeof(fftwf_complex) * REF_BINS);
    if (frame && spec) {
        *fwd = fftwf_plan_dft_r2c_1d(REF_FFT, frame, spec, FFTW_ESTIMATE);
        *inv = fftwf_plan_dft_c2r_1d(REF_FFT, spec, frame, FFTW_ESTIMATE);
    }
    fftwf_free(frame), fftwf_free(spec);
    return *fwd && *inv ? 0 : -1;
}

void refiner_load(loader_t *L, refiner_t *r) {
    if (L->failed || !has_tensor(L, "ref.inp.w")) return;
    r->present = 1;
    get_linear(L, &r->cond, "ref.cond", REF_FEAT, REF_MAPS * REF_SPREAD);
    get_conv2(L, &r->inp, "ref.inp", 3, 5, REF_IN, REF_CH);
    get_conv2(L, &r->low, "ref.low", 1, 4, REF_CH, REF_DEEP);
    get_conv2(L, &r->high, "ref.high", 1, 3, REF_DEEP, 2 * REF_CH);
    get_conv2(L, &r->out, "ref.out", 1, 5, REF_CH, 4);
    get_frame_norm(L, &r->inp_norm, "ref.inp_norm", REF_CH);
    get_frame_norm(L, &r->mid_norm, "ref.mid_norm", REF_DEEP);
    get_frame_norm(L, &r->out_norm, "ref.out_norm", REF_CH);
    get_block(L, &r->enc, "ref", "enc.0", REF_CH);
    get_block(L, &r->dec, "ref", "dec.0", REF_CH);
    for (int i = 0; i < REF_MID; i++) {
        char p[16];
        snprintf(p, sizeof p, "mid.%d", i);
        get_block(L, &r->mid[i], "ref", p, REF_DEEP);
    }
    get_taps(L, &r->interp, "ref.interp", REF_ENV);
    get_taps(L, &r->spread, "ref.spread", REF_SPREAD);
    r->minphase = need(L, "ref.minphase", 2, REF_ENV, REF_BINS, 0);
    for (int n = 0; n < REF_FFT; n++) r->win[n] = (float)sqrt(0.5 - 0.5 * cos(2.0 * M_PI * n / REF_FFT));
}

int refiner_plan(refiner_t *r) { return fft_plan_pair(&r->fwd, &r->inv); }

void refiner_free(refiner_t *r) {
    if (r->fwd) fftwf_destroy_plan(r->fwd);
    if (r->inv) fftwf_destroy_plan(r->inv);
}

/* Frame t of a zero-padded convolution: centred in time, frequency padding pad, frequency stride; y: Fo x out. */
static void conv2_frame(const conv2_t *c, const float *x, int T, int Fi, int t, int pad, int stride, int Fo, float *y) {
    for (int f = 0; f < Fo; f++) memcpy(y + (size_t)f * c->out, c->b, sizeof(float) * c->out);
    for (int dt = 0; dt < c->kt; dt++) {
        const int s = t + dt - c->kt / 2;
        if (s < 0 || s >= T) continue;
        if (stride == 1) {
            for (int df = 0; df < c->kf; df++) {
                const int f0 = pad - df > 0 ? pad - df : 0;
                const int f1 = Fi + pad - df < Fo ? Fi + pad - df : Fo;
                if (f1 > f0) {
                    const float *xp = x + ((size_t)s * Fi + f0 + df - pad) * c->in;
                    if (c->q_mode == 2 && dt == 0 && df < c->kf)
                        serce_linear_q_dispatch(&c->q_tap[df], xp, f1 - f0, y + (size_t)f0 * c->out, NULL, 1);
                    else
                        linear_packed_add(c->w, c->kt * c->kf * c->in, (dt * c->kf + df) * c->in, c->in, c->out,
                                          xp, f1 - f0, y + (size_t)f0 * c->out, NULL, 0);
                }
            }
            continue;
        }
        for (int f = 0; f < Fo; f++) {
            const int first = f * stride - pad, lo = first < 0 ? -first : 0, hi = first + c->kf > Fi ? Fi - first : c->kf;
            if (hi > lo) {
                linear_packed_add(c->w, c->kt * c->kf * c->in, (dt * c->kf + lo) * c->in, (hi - lo) * c->in, c->out,
                                  x + ((size_t)s * Fi + first + lo) * c->in, 1, y + (size_t)f * c->out, NULL, 0);
            }
        }
    }
}

/* Frame t of a kt=1, stride=2 convolution using pack (Fo * kf * in floats) so one GEMM handles all Fo bins. */
static void conv2_stride2_frame(const conv2_t *c, const float *x, int Fi, int t, int pad, int Fo, float *y, float *pack) {
    const int row_in = c->kf * c->in;
    const float *xt = x + (size_t)t * Fi * c->in;
    for (int f = 0; f < Fo; f++) {
        float *dst = pack + (size_t)f * row_in;
        const int first = f * 2 - pad, lo = first < 0 ? -first : 0, hi = first + c->kf > Fi ? Fi - first : c->kf;
        if (lo > 0) memset(dst, 0, sizeof(float) * (size_t)lo * c->in);
        if (hi > lo) memcpy(dst + (size_t)lo * c->in, xt + (size_t)(first + lo) * c->in, sizeof(float) * (size_t)(hi - lo) * c->in);
        if (hi < c->kf) memset(dst + (size_t)hi * c->in, 0, sizeof(float) * (size_t)(c->kf - hi) * c->in);
    }
    if (c->q_mode == 1)
        serce_linear_q_dispatch(&c->q_low, pack, Fo, y, c->b, 0);
    else
        linear_packed_add(c->w, row_in, 0, row_in, c->out, pack, Fo, y, c->b, 0);
}

/* FrameNorm on one frame (F x ch), in place. */
static void frame_norm(const frame_norm_t *n, float *x, int F, int ch) {
#ifdef SERCE_SCALAR_KERNEL
#if defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
    if (serce_vfp_vec && F >= 1 && ch >= 8 && (ch & 7) == 0 && ch <= 128) {
        serce_frame_norm_vfpvec(x, F, ch, n->g, n->b);
        return;
    }
#endif
    const int N = F * ch;
    const float inv_n = 1.0f / (float)N;
    float m0 = 0.0f, m1 = 0.0f, m2 = 0.0f, m3 = 0.0f;
    int i = 0;
    for (; i + 4 <= N; i += 4) m0 += x[i], m1 += x[i + 1], m2 += x[i + 2], m3 += x[i + 3];
    for (; i < N; i++) m0 += x[i];
    const float mean = ((m0 + m1) + (m2 + m3)) * inv_n;
    float v0 = 0.0f, v1 = 0.0f, v2 = 0.0f, v3 = 0.0f;
    for (i = 0; i + 4 <= N; i += 4) {
        const float d0 = x[i] - mean, d1 = x[i + 1] - mean, d2 = x[i + 2] - mean, d3 = x[i + 3] - mean;
        v0 += d0 * d0, v1 += d1 * d1, v2 += d2 * d2, v3 += d3 * d3;
    }
    for (; i < N; i++) {
        const float d = x[i] - mean;
        v0 += d * d;
    }
    const float inv = 1.0f / sqrtf(((v0 + v1) + (v2 + v3)) * inv_n + 1e-6f);
    if (ch <= 128) {
        float g_eff[128];
        for (int c = 0; c < ch; c++) g_eff[c] = inv * n->g[c];
        for (int f = 0; f < F; f++) {
            float *xf = x + (size_t)f * ch;
            for (int c = 0; c < ch; c++) xf[c] = (xf[c] - mean) * g_eff[c] + n->b[c];
        }
    } else {
        for (int f = 0; f < F; f++) {
            float *xf = x + (size_t)f * ch;
            for (int c = 0; c < ch; c++) xf[c] = (xf[c] - mean) * (inv * n->g[c]) + n->b[c];
        }
    }
#elif defined(SERCE_ARMV7_NEON)
    const int N = F * ch;
    const float mean = sum_f32(x, N) / (float)N;
    const float32x4_t vm = vdupq_n_f32(mean);
    float32x4_t vs = vdupq_n_f32(0.0f);
    int i = 0;
    for (; i + 4 <= N; i += 4) {
        const float32x4_t d = vsubq_f32(vld1q_f32(x + i), vm);
        vs = vmlaq_f32(vs, d, d);
    }
    const float32x2_t v2 = vadd_f32(vget_low_f32(vs), vget_high_f32(vs));
    float var = vget_lane_f32(vpadd_f32(v2, v2), 0);
    for (; i < N; i++) {
        const float d = x[i] - mean;
        var += d * d;
    }
    const float inv = 1.0f / sqrtf(var / (float)N + 1e-6f);
    if (ch <= 128) {
        float g_eff[128];
        for (int c = 0; c < ch; c++) g_eff[c] = inv * n->g[c];
        for (int f = 0; f < F; f++) {
            float *xf = x + (size_t)f * ch;
            int c = 0;
            for (; c + 4 <= ch; c += 4)
                vst1q_f32(xf + c, vmlaq_f32(vld1q_f32(n->b + c), vsubq_f32(vld1q_f32(xf + c), vm), vld1q_f32(g_eff + c)));
            for (; c < ch; c++) xf[c] = (xf[c] - mean) * g_eff[c] + n->b[c];
        }
    } else {
        for (int f = 0; f < F; f++) {
            float *xf = x + (size_t)f * ch;
            for (int c = 0; c < ch; c++) xf[c] = (xf[c] - mean) * (inv * n->g[c]) + n->b[c];
        }
    }
#else
    const int N = F * ch;
    serce_vec_t ms = {0};
    int i = 0;
    for (; i + SERCE_VEC_W <= N; i += SERCE_VEC_W) ms += *(const serce_vec_t *)(x + i);
    float mean = hsum_vec(ms);
    for (; i < N; i++) mean += x[i];
    mean /= N;
    serce_vec_t vm;
    for (int k = 0; k < SERCE_VEC_W; k++) vm[k] = mean;
    serce_vec_t vs = {0};
    for (i = 0; i + SERCE_VEC_W <= N; i += SERCE_VEC_W) {
        const serce_vec_t d = *(const serce_vec_t *)(x + i) - vm;
        vs += d * d;
    }
    float var = hsum_vec(vs);
    for (; i < N; i++) {
        const float d = x[i] - mean;
        var += d * d;
    }
    const float inv = 1.0f / sqrtf(var / N + 1e-6f);
    if (ch <= 128) {
        float g_eff[128];
        for (int c = 0; c < ch; c++) g_eff[c] = inv * n->g[c];
        for (int f = 0; f < F; f++) {
            float *xf = x + (size_t)f * ch;
            int c = 0;
            for (; c + SERCE_VEC_W <= ch; c += SERCE_VEC_W) {
                serce_vec_t *p = (serce_vec_t *)(xf + c);
                *p = (*p - vm) * *(const serce_vec_t *)(g_eff + c) + *(const serce_vec_t *)(n->b + c);
            }
            for (; c < ch; c++) xf[c] = (xf[c] - mean) * g_eff[c] + n->b[c];
        }
    } else {
        for (int f = 0; f < F; f++) {
            float *xf = x + (size_t)f * ch;
            for (int c = 0; c < ch; c++) xf[c] = (xf[c] - mean) * (inv * n->g[c]) + n->b[c];
        }
    }
#endif
}

/* 7x7 depthwise pixel at (t, f) over [s0,s1) x [j0,j1), packed per vector width. */
#ifdef SERCE_SCALAR_KERNEL
static inline void dw7_pixel_ch4(const float *wc, const float *x, int F, int ch, int t, int f, int c, int s0, int s1, int j0,
                                 int j1, float *d) {
    float a0 = 0, a1 = 0, a2 = 0, a3 = 0;
    for (int s = s0; s < s1; s++) {
        const float *w = wc + (size_t)(s * 7 + j0) * 4;
        const float *v = x + ((size_t)(t + s - 3) * F + f + j0 - 3) * ch + c;
        for (int j = j0; j < j1; j++, w += 4, v += ch) {
            a0 += w[0] * v[0], a1 += w[1] * v[1], a2 += w[2] * v[2], a3 += w[3] * v[3];
        }
    }
    memcpy(d + (size_t)f * ch + c, (float[4]){a0, a1, a2, a3}, 4 * sizeof(float));
}
#elif defined(SERCE_ARMV7_NEON)
static inline void dw7_pixel_vec(const float *wc, const float *x, int F, int ch, int t, int f, int c, int s0, int s1, int j0,
                                 int j1, float *d) {
    float32x4_t sum = vdupq_n_f32(0.0f);
    for (int s = s0; s < s1; s++) {
        const float *w = wc + (size_t)(s * 7 + j0) * 4;
        const float *v = x + ((size_t)(t + s - 3) * F + f + j0 - 3) * ch + c;
        for (int j = j0; j < j1; j++, w += 4, v += ch) sum = vmlaq_f32(sum, vld1q_f32(w), vld1q_f32(v));
    }
    vst1q_f32(d + (size_t)f * ch + c, sum);
}

static inline void dw7_strip6_vec(const float *wc, const float *x, int F, int ch, int t, int f, int c, int s0, int s1,
                                  float *d) {
    float32x4_t a0 = vdupq_n_f32(0.0f), a1 = a0, a2 = a0, a3 = a0, a4 = a0, a5 = a0;
    const size_t row_step = (size_t)F * ch;
    const float *xp_row = x + ((size_t)(t + s0 - 3) * F + (f - 3)) * ch + c;
    const float *wp = wc + (size_t)(s0 * 7) * 4;
    for (int s = s0; s < s1; s++, xp_row += row_step, wp += 28) {
        const float32x4_t w0 = vld1q_f32(wp + 0), w1 = vld1q_f32(wp + 4), w2 = vld1q_f32(wp + 8);
        const float32x4_t w3 = vld1q_f32(wp + 12), w4 = vld1q_f32(wp + 16), w5 = vld1q_f32(wp + 20), w6 = vld1q_f32(wp + 24);
        const float *xp = xp_row;
        float32x4_t xv;
        xv = vld1q_f32(xp); xp += ch; a0 = vmlaq_f32(a0, xv, w0);
        xv = vld1q_f32(xp); xp += ch; a0 = vmlaq_f32(a0, xv, w1); a1 = vmlaq_f32(a1, xv, w0);
        xv = vld1q_f32(xp); xp += ch; a0 = vmlaq_f32(a0, xv, w2); a1 = vmlaq_f32(a1, xv, w1); a2 = vmlaq_f32(a2, xv, w0);
        xv = vld1q_f32(xp); xp += ch; a0 = vmlaq_f32(a0, xv, w3); a1 = vmlaq_f32(a1, xv, w2); a2 = vmlaq_f32(a2, xv, w1); a3 = vmlaq_f32(a3, xv, w0);
        xv = vld1q_f32(xp); xp += ch; a0 = vmlaq_f32(a0, xv, w4); a1 = vmlaq_f32(a1, xv, w3); a2 = vmlaq_f32(a2, xv, w2); a3 = vmlaq_f32(a3, xv, w1); a4 = vmlaq_f32(a4, xv, w0);
        xv = vld1q_f32(xp); xp += ch; a0 = vmlaq_f32(a0, xv, w5); a1 = vmlaq_f32(a1, xv, w4); a2 = vmlaq_f32(a2, xv, w3); a3 = vmlaq_f32(a3, xv, w2); a4 = vmlaq_f32(a4, xv, w1); a5 = vmlaq_f32(a5, xv, w0);
        xv = vld1q_f32(xp); xp += ch; a0 = vmlaq_f32(a0, xv, w6); a1 = vmlaq_f32(a1, xv, w5); a2 = vmlaq_f32(a2, xv, w4); a3 = vmlaq_f32(a3, xv, w3); a4 = vmlaq_f32(a4, xv, w2); a5 = vmlaq_f32(a5, xv, w1);
        xv = vld1q_f32(xp); xp += ch; a1 = vmlaq_f32(a1, xv, w6); a2 = vmlaq_f32(a2, xv, w5); a3 = vmlaq_f32(a3, xv, w4); a4 = vmlaq_f32(a4, xv, w3); a5 = vmlaq_f32(a5, xv, w2);
        xv = vld1q_f32(xp); xp += ch; a2 = vmlaq_f32(a2, xv, w6); a3 = vmlaq_f32(a3, xv, w5); a4 = vmlaq_f32(a4, xv, w4); a5 = vmlaq_f32(a5, xv, w3);
        xv = vld1q_f32(xp); xp += ch; a3 = vmlaq_f32(a3, xv, w6); a4 = vmlaq_f32(a4, xv, w5); a5 = vmlaq_f32(a5, xv, w4);
        xv = vld1q_f32(xp); xp += ch; a4 = vmlaq_f32(a4, xv, w6); a5 = vmlaq_f32(a5, xv, w5);
        xv = vld1q_f32(xp); a5 = vmlaq_f32(a5, xv, w6);
    }
    float *dp = d + (size_t)f * ch + c;
    vst1q_f32(dp, a0); dp += ch;
    vst1q_f32(dp, a1); dp += ch;
    vst1q_f32(dp, a2); dp += ch;
    vst1q_f32(dp, a3); dp += ch;
    vst1q_f32(dp, a4); dp += ch;
    vst1q_f32(dp, a5);
}
#else
static inline void dw7_pixel_vec(const float *wc, const float *x, int F, int ch, int t, int f, int c, int s0, int s1, int j0,
                                 int j1, float *d) {
    serce_vec_t sum = {0};
    for (int s = s0; s < s1; s++) {
        const float *w = wc + (size_t)(s * 7 + j0) * SERCE_VEC_W;
        const float *v = x + ((size_t)(t + s - 3) * F + f + j0 - 3) * ch + c;
        for (int j = j0; j < j1; j++, w += SERCE_VEC_W, v += ch)
            sum += *(const serce_vec_t *)w * *(const serce_vec_t *)v;
    }
    *(serce_vec_t *)(d + (size_t)f * ch + c) = sum;
}

/* 6-pixel sliding-window 7x7 depthwise strip for one packed channel vector (14 vector regs total: 6 acc + 7 w + 1 x). */
static inline void dw7_strip6_vec(const float *wc, const float *x, int F, int ch, int t, int f, int c, int s0, int s1,
                                  float *d) {
    serce_vec_t a0 = {0}, a1 = {0}, a2 = {0}, a3 = {0}, a4 = {0}, a5 = {0};
    const size_t row_step = (size_t)F * ch;
    const float *xp_row = x + ((size_t)(t + s0 - 3) * F + (f - 3)) * ch + c;
    const float *wp = wc + (size_t)(s0 * 7) * SERCE_VEC_W;
    for (int s = s0; s < s1; s++, xp_row += row_step, wp += 7 * SERCE_VEC_W) {
        const serce_vec_t w0 = *(const serce_vec_t *)(wp + 0 * SERCE_VEC_W);
        const serce_vec_t w1 = *(const serce_vec_t *)(wp + 1 * SERCE_VEC_W);
        const serce_vec_t w2 = *(const serce_vec_t *)(wp + 2 * SERCE_VEC_W);
        const serce_vec_t w3 = *(const serce_vec_t *)(wp + 3 * SERCE_VEC_W);
        const serce_vec_t w4 = *(const serce_vec_t *)(wp + 4 * SERCE_VEC_W);
        const serce_vec_t w5 = *(const serce_vec_t *)(wp + 5 * SERCE_VEC_W);
        const serce_vec_t w6 = *(const serce_vec_t *)(wp + 6 * SERCE_VEC_W);
        const float *xp = xp_row;
        serce_vec_t xv;
        xv = *(const serce_vec_t *)xp; xp += ch;
        a0 += xv * w0;
        xv = *(const serce_vec_t *)xp; xp += ch;
        a0 += xv * w1; a1 += xv * w0;
        xv = *(const serce_vec_t *)xp; xp += ch;
        a0 += xv * w2; a1 += xv * w1; a2 += xv * w0;
        xv = *(const serce_vec_t *)xp; xp += ch;
        a0 += xv * w3; a1 += xv * w2; a2 += xv * w1; a3 += xv * w0;
        xv = *(const serce_vec_t *)xp; xp += ch;
        a0 += xv * w4; a1 += xv * w3; a2 += xv * w2; a3 += xv * w1; a4 += xv * w0;
        xv = *(const serce_vec_t *)xp; xp += ch;
        a0 += xv * w5; a1 += xv * w4; a2 += xv * w3; a3 += xv * w2; a4 += xv * w1; a5 += xv * w0;
        xv = *(const serce_vec_t *)xp; xp += ch;
        a0 += xv * w6; a1 += xv * w5; a2 += xv * w4; a3 += xv * w3; a4 += xv * w2; a5 += xv * w1;
        xv = *(const serce_vec_t *)xp; xp += ch;
        a1 += xv * w6; a2 += xv * w5; a3 += xv * w4; a4 += xv * w3; a5 += xv * w2;
        xv = *(const serce_vec_t *)xp; xp += ch;
        a2 += xv * w6; a3 += xv * w5; a4 += xv * w4; a5 += xv * w3;
        xv = *(const serce_vec_t *)xp; xp += ch;
        a3 += xv * w6; a4 += xv * w5; a5 += xv * w4;
        xv = *(const serce_vec_t *)xp; xp += ch;
        a4 += xv * w6; a5 += xv * w5;
        xv = *(const serce_vec_t *)xp;
        a5 += xv * w6;
    }
    float *dp = d + (size_t)f * ch + c;
    *(serce_vec_t *)dp = a0; dp += ch;
    *(serce_vec_t *)dp = a1; dp += ch;
    *(serce_vec_t *)dp = a2; dp += ch;
    *(serce_vec_t *)dp = a3; dp += ch;
    *(serce_vec_t *)dp = a4; dp += ch;
    *(serce_vec_t *)dp = a5;
}
#endif

/* One residual block: y = x + gamma * down(gelu(up(norm(dw(x))))). d, big: one frame of ch and 2 ch channels. */
static void ref_block(const ref_block_t *b, const float *x, int T, int F, float *y, float *d, float *big) {
    const int ch = b->ch;
    for (int t = 0; t < T; t++) {
        const int s0 = t < 3 ? 3 - t : 0, s1 = T - t + 3 < 7 ? T - t + 3 : 7;
#ifdef SERCE_SCALAR_KERNEL
        for (int c = 0; c < ch; c += 8) {
            if (F >= 7) {
                for (int sub = 0; sub < 8 && c + sub < ch; sub += 4) {
                    const int cc = c + sub;
                    const float *wc = b->dw + (size_t)(cc / 4) * 49 * 4;
                    for (int f = 0; f < 3; f++) dw7_pixel_ch4(wc, x, F, ch, t, f, cc, s0, s1, 3 - f, 7, d);
                }
                for (int f0 = 3; f0 < F - 3; f0 += 32) {
                    const int fn = (F - 3) - f0 < 32 ? (F - 3) - f0 : 32;
                    for (int sub = 0; sub < 8 && c + sub < ch; sub += 4) {
                        const int cc = c + sub;
                        const float *wc = b->dw + (size_t)(cc / 4) * 49 * 4;
#if defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
                        const int pairs = fn >> 1;
                        if (serce_vfp_vec && pairs > 0) {
                            serce_dw7_strip2_vfpvec(wc + (size_t)s0 * 7 * 4,
                                                    x + ((size_t)(t + s0 - 3) * F + (f0 - 3)) * ch + cc, s1 - s0, pairs,
                                                    ch * (int)sizeof(float), F * ch * (int)sizeof(float),
                                                    d + (size_t)f0 * ch + cc);
                            if (fn & 1) dw7_pixel_ch4(wc, x, F, ch, t, f0 + fn - 1, cc, s0, s1, 0, 7, d);
                        } else
#endif
                        {
                            for (int f = f0; f < f0 + fn; f++) dw7_pixel_ch4(wc, x, F, ch, t, f, cc, s0, s1, 0, 7, d);
                        }
                    }
                }
                for (int sub = 0; sub < 8 && c + sub < ch; sub += 4) {
                    const int cc = c + sub;
                    const float *wc = b->dw + (size_t)(cc / 4) * 49 * 4;
                    for (int f = F - 3; f < F; f++) dw7_pixel_ch4(wc, x, F, ch, t, f, cc, s0, s1, 0, F - f + 3, d);
                }
            } else {
                for (int sub = 0; sub < 8 && c + sub < ch; sub += 4) {
                    const int cc = c + sub;
                    const float *wc = b->dw + (size_t)(cc / 4) * 49 * 4;
                    for (int f = 0; f < F; f++) {
                        const int j0 = f < 3 ? 3 - f : 0, j1 = F - f + 3 < 7 ? F - f + 3 : 7;
                        dw7_pixel_ch4(wc, x, F, ch, t, f, cc, s0, s1, j0, j1, d);
                    }
                }
            }
        }
#else
        if (ch >= SERCE_VEC_W && (ch % SERCE_VEC_W) == 0) {
            if (F >= 7) {
                for (int f = 0; f < 3; f++)
                    for (int cc = 0; cc < ch; cc += SERCE_VEC_W) {
                        const float *wc = b->dw + (size_t)(cc / SERCE_VEC_W) * 49 * SERCE_VEC_W;
                        dw7_pixel_vec(wc, x, F, ch, t, f, cc, s0, s1, 3 - f, 7, d);
                    }
                int f = 3;
                for (; f + 6 <= F - 3; f += 6)
                    for (int cc = 0; cc < ch; cc += SERCE_VEC_W) {
                        const float *wc = b->dw + (size_t)(cc / SERCE_VEC_W) * 49 * SERCE_VEC_W;
                        dw7_strip6_vec(wc, x, F, ch, t, f, cc, s0, s1, d);
                    }
                for (; f < F - 3; f++)
                    for (int cc = 0; cc < ch; cc += SERCE_VEC_W) {
                        const float *wc = b->dw + (size_t)(cc / SERCE_VEC_W) * 49 * SERCE_VEC_W;
                        dw7_pixel_vec(wc, x, F, ch, t, f, cc, s0, s1, 0, 7, d);
                    }
                for (int f2 = F - 3; f2 < F; f2++)
                    for (int cc = 0; cc < ch; cc += SERCE_VEC_W) {
                        const float *wc = b->dw + (size_t)(cc / SERCE_VEC_W) * 49 * SERCE_VEC_W;
                        dw7_pixel_vec(wc, x, F, ch, t, f2, cc, s0, s1, 0, F - f2 + 3, d);
                    }
            } else {
                for (int f = 0; f < F; f++) {
                    const int j0 = f < 3 ? 3 - f : 0, j1 = F - f + 3 < 7 ? F - f + 3 : 7;
                    for (int cc = 0; cc < ch; cc += SERCE_VEC_W) {
                        const float *wc = b->dw + (size_t)(cc / SERCE_VEC_W) * 49 * SERCE_VEC_W;
                        dw7_pixel_vec(wc, x, F, ch, t, f, cc, s0, s1, j0, j1, d);
                    }
                }
            }
        } else {
            for (int f = 0; f < F; f++) {
                const int j0 = f < 3 ? 3 - f : 0, j1 = F - f + 3 < 7 ? F - f + 3 : 7;
                float *df = d + (size_t)f * ch;
                memset(df, 0, sizeof(float) * ch);
                for (int s = s0; s < s1; s++)
                    for (int j = j0; j < j1; j++) {
                        const float *wp = b->dw + (size_t)(s * 7 + j) * ch;
                        const float *vp = x + ((size_t)(t + s - 3) * F + f + j - 3) * ch;
                        for (int c = 0; c < ch; c++) df[c] += wp[c] * vp[c];
                    }
            }
        }
#endif
        frame_norm(&b->norm, d, F, ch);
        linear(&b->up, d, F, big);
        gelu_fast(big, (size_t)F * 2 * ch);
        linear(&b->down, big, F, d);
        add_gated_rows(y + (size_t)t * F * ch, x + (size_t)t * F * ch, d, b->gamma, F, ch);
    }
}

static inline float tap(const taps_t *x, const float *bands, int k) {
    return bands[x->idx[k][0]] * x->w[k][0] + bands[x->idx[k][1]] * x->w[k][1];
}

/* Frame t of torch.stft (centred, reflected at the ends) of the L samples in x. */
static void stft_frame_plan(fftwf_plan fwd, const float *win, const float *x, int L, int t, float *frame, fftwf_complex *spec) {
    for (int n = 0; n < REF_FFT; n++) {
        int s = t * SERCE_HOP - REF_FFT / 2 + n;
        if (s < 0) s = -s;
        if (s >= L) s = 2 * (L - 1) - s;
        frame[n] = s >= 0 && s < L ? x[s] * win[n] : 0.0f;
    }
    fftwf_execute_dft_r2c(fwd, frame, spec);
}

static void stft_frame(const refiner_t *r, const float *x, int L, int t, float *frame, fftwf_complex *spec) {
    stft_frame_plan(r->fwd, r->win, x, L, t, frame, spec);
}

int refiner_run(const refiner_t *r, const float *feat, const float *o, const float *src, int src_fft, int F, uint64_t *rng, float *wav) {
    const int L = (F - 1) * SERCE_HOP, head = REF_ENV + 2 + REF_APER;
    if (L <= 0) return 0;
    const float noise_std = (float)sqrt(0.375 / src_fft), unit = noise_std * sqrtf(REF_FFT / 2);
    const size_t full = (size_t)F * REF_BINS;
    float *pulses = malloc(sizeof(float) * L), *noise = calloc(L, sizeof(float)), *mag = malloc(sizeof(float) * full);
    float *in = malloc(sizeof(float) * full * REF_IN), *x = malloc(sizeof(float) * full * REF_CH), *x2 = malloc(sizeof(float) * full * REF_CH);
    float *y = malloc(sizeof(float) * F * REF_LOW * REF_DEEP), *y2 = malloc(sizeof(float) * F * REF_LOW * REF_DEEP);
    float *d = malloc(sizeof(float) * (REF_BINS + 1) * REF_DEEP), *big = malloc(sizeof(float) * (REF_BINS + 1) * 2 * REF_DEEP);
    float *frame = fftwf_malloc(sizeof(float) * REF_FFT), *swap;
    fftwf_complex *spec = fftwf_malloc(sizeof(fftwf_complex) * REF_BINS);
    int rc = -1;
    if (!pulses || !noise || !mag || !in || !x || !x2 || !y || !y2 || !d || !big || !frame || !spec) goto done;

    /* The vocoder analyses its pulse train with one Hann window and resynthesizes it with another. That only scales the
     * samples: by one, or by less where frames are missing at the ends. */
    const int half = src_fft / 2;
    for (int s = 0; s < L; s++) {
        double w = 0.0;
        for (int t = s < half ? 0 : (s - half) / SERCE_HOP + 1; t < F && t * SERCE_HOP - half <= s; t++) {
            const double hann = 0.5 - 0.5 * cos(2.0 * M_PI * (s + half - t * SERCE_HOP) / src_fft);
            w += hann * hann;
        }
        pulses[s] = src[s + half] * (float)(w * 4.0 / 3.0 * 2.0 * SERCE_HOP / src_fft);
        if (rng) noise[s] = noise_std * gauss(rng);
    }

    /* The network's view: harmonics, noise, level, noise share, position and features per bin */
    for (int t = 0; t < F; t++) {
        const float *ot = o + (size_t)t * head;
        float env[REF_ENV], phase[REF_BINS] = {0}, maps[REF_MAPS * REF_SPREAD], *it = in + (size_t)t * REF_BINS * REF_IN;
        float *mt = mag + (size_t)t * REF_BINS, level = 0.0f;
        for (int b = 0; b < REF_ENV; b++) {
            const float e = env[b] = fminf(fmaxf(ot[b], -10.0f), 6.0f), *row = r->minphase + (size_t)b * REF_BINS;
            for (int k = 0; k < REF_BINS; k++) phase[k] += e * row[k];
        }
        for (int k = 0; k < REF_BINS; k++) level += mt[k] = tap(&r->interp, env, k);
        level /= REF_BINS;
        linear(&r->cond, feat + (size_t)t * REF_FEAT, 1, maps);
        const float voiced = sigmoid(ot[REF_ENV + 1]);
        stft_frame(r, pulses, L, t, frame, spec);
        for (int k = 0; k < REF_BINS; k++) {
            float *q = it + k * REF_IN;
            const float a = 1.0f - voiced * (1.0f - sigmoid(lerp_at(ot + REF_ENV + 2, REF_APER, k, REF_BINS)));
            const float coh = sqrtf(fmaxf(1.0f - a * a, 1e-6f)) / unit, c = cosf(phase[k]) * coh, s = sinf(phase[k]) * coh;
            q[0] = spec[k][0] * c - spec[k][1] * s;
            q[1] = spec[k][0] * s + spec[k][1] * c;
            q[4] = (mt[k] - level) / 2;
            q[5] = a;
            q[6] = -1.0f + 2.0f * k / (REF_BINS - 1);
            for (int m = 0; m < REF_MAPS; m++) q[7 + m] = tap(&r->spread, maps + m * REF_SPREAD, k);
        }
        stft_frame(r, noise, L, t, frame, spec);
        for (int k = 0; k < REF_BINS; k++) it[k * REF_IN + 2] = spec[k][0] * it[k * REF_IN + 5] / unit, it[k * REF_IN + 3] = spec[k][1] * it[k * REF_IN + 5] / unit;
    }

    for (int t = 0; t < F; t++) {
        float *xt = x + (size_t)t * REF_BINS * REF_CH;
        conv2_frame(&r->inp, in, F, REF_BINS, t, 2, 1, REF_BINS, xt);
        frame_norm(&r->inp_norm, xt, REF_BINS, REF_CH);
    }
    ref_block(&r->enc, x, F, REF_BINS, x2, d, big);
    swap = x, x = x2, x2 = swap;
    for (int t = 0; t < F; t++) conv2_stride2_frame(&r->low, x, REF_BINS, t, 2, REF_LOW, y + (size_t)t * REF_LOW * REF_DEEP, big);
    for (int i = 0; i < REF_MID; i++) {
        ref_block(&r->mid[i], y, F, REF_LOW, y2, d, big);
        swap = y, y = y2, y2 = swap;
    }
    for (int t = 0; t < F; t++) { /* each half-resolution bin makes two */
        frame_norm(&r->mid_norm, y + (size_t)t * REF_LOW * REF_DEEP, REF_LOW, REF_DEEP);
        conv2_frame(&r->high, y, F, REF_LOW, t, 1, 1, REF_LOW, d);
        add(x + (size_t)t * REF_BINS * REF_CH, d, REF_BINS * REF_CH);
    }
    ref_block(&r->dec, x, F, REF_BINS, x2, d, big);

    memset(wav, 0, sizeof(float) * L);
    for (int t = 0; t < F; t++) {
        const float *it = in + (size_t)t * REF_BINS * REF_IN, *mt = mag + (size_t)t * REF_BINS;
        frame_norm(&r->out_norm, x2 + (size_t)t * REF_BINS * REF_CH, REF_BINS, REF_CH);
        conv2_frame(&r->out, x2, F, REF_BINS, t, 2, 1, REF_BINS, d);
        for (int k = 0; k < REF_BINS; k++) {
            const float *q = it + k * REF_IN, *c = d + k * 4;
            const float gh = expf(2.0f * tanhf(c[2] / 2)), gn = expf(2.0f * tanhf(c[3] / 2)), m = expf(mt[k]) * unit / REF_FFT;
            spec[k][0] = m * (q[0] * gh + q[2] * gn + c[0]);
            spec[k][1] = m * (q[1] * gh + q[3] * gn + c[1]);
        }
        fftwf_execute_dft_c2r(r->inv, spec, frame);
        for (int n = 0; n < REF_FFT; n++) {
            const int s = t * SERCE_HOP - REF_FFT / 2 + n;
            if (s >= 0 && s < L) wav[s] += frame[n] * r->win[n];
        }
    }
    rc = 0;
done:
    free(pulses), free(noise), free(mag), free(in), free(x), free(x2), free(y), free(y2), free(d), free(big);
    fftwf_free(frame), fftwf_free(spec);
    return rc;
}

/* ---------------------------------------------------------------- wavehax_vocoder.py: WavehaxVocoder. Arrays are time x frequency x channels. */

__attribute__((optimize("fp-contract=off"))) static float wavehax_f0(float o0) {
    return expf(4.1f + 2.3f * sigmoid(o0)) - 1.0f;
}

void wavehax_load(loader_t *L, wavehax_t *w) {
    if (L->failed || !has_tensor(L, "wh.inp.w")) return;
    w->present = 1;
    w->prior_s = need(L, "wh.prior_s", 1, REF_BINS, 0, 0);
    w->prior_b = need(L, "wh.prior_b", 1, REF_BINS, 0, 0);
    get_taps(L, &w->mel_to_lin, "wh.mel_to_lin", MEL);
    get_taps(L, &w->spread, "wh.spread", WH_BANDS);
    get_conv(L, &w->mel_inp, "wh.mel_inp", 5, MEL, WH_MEL_DIM);
    get_norm(L, &w->mel_norm0, "wh.mel_norm0", WH_MEL_DIM);
    for (int i = 0; i < WH_MEL_BLOCKS; i++) {
        char p[64];
#define P(s) (snprintf(p, sizeof p, "wh.mel_blk.%d." s, i), p)
        get_dw(L, &w->mel_blk[i].dw, P("dw"), 7, WH_MEL_DIM);
        get_norm(L, &w->mel_blk[i].norm, P("norm"), WH_MEL_DIM);
        get_linear(L, &w->mel_blk[i].pw1, P("pw1"), WH_MEL_DIM, 2 * WH_MEL_DIM);
        get_linear(L, &w->mel_blk[i].pw2, P("pw2"), 2 * WH_MEL_DIM, WH_MEL_DIM);
        w->mel_blk[i].gamma = need(L, P("gamma"), 1, WH_MEL_DIM, 0, 0);
#undef P
    }
    get_norm(L, &w->mel_norm, "wh.mel_norm", WH_MEL_DIM);
    get_linear(L, &w->f0_head, "wh.f0_head", WH_MEL_DIM, 2);
    get_linear(L, &w->cond, "wh.cond", WH_MEL_DIM, WH_MAPS * WH_BANDS);
    get_conv2(L, &w->inp, "wh.inp", 3, 5, WH_IN, WH_CH);
    get_conv2(L, &w->low, "wh.low", 1, 4, WH_CH, WH_DEEP);
    get_conv2(L, &w->high, "wh.high", 1, 3, WH_DEEP, 2 * WH_CH);
    get_conv2(L, &w->out, "wh.out", 1, 5, WH_CH, 5);
    get_frame_norm(L, &w->inp_norm, "wh.inp_norm", WH_CH);
    get_frame_norm(L, &w->mid_norm, "wh.mid_norm", WH_DEEP);
    get_frame_norm(L, &w->out_norm, "wh.out_norm", WH_CH);
    get_block(L, &w->enc, "wh", "enc.0", WH_CH);
    get_block(L, &w->dec, "wh", "dec.0", WH_CH);
    for (int i = 0; i < WH_MID; i++) {
        char p[16];
        snprintf(p, sizeof p, "mid.%d", i);
        get_block(L, &w->mid[i], "wh", p, WH_DEEP);
    }
    for (int n = 0; n < REF_FFT; n++) w->win[n] = (float)sqrt(0.5 - 0.5 * cos(2.0 * M_PI * n / REF_FFT));
}

int wavehax_plan(wavehax_t *w) { return fft_plan_pair(&w->fwd, &w->inv); }

void wavehax_free(wavehax_t *w) {
    if (w->fwd) fftwf_destroy_plan(w->fwd);
    if (w->inv) fftwf_destroy_plan(w->inv);
}

int wavehax_run(const wavehax_t *w, const float *mel, int F, uint64_t *rng, float *wav) {
    if (F < 1) return -1;
    const int L = (F - 1) * SERCE_HOP;
    if (L <= 0) return 0;
    const float unit = 0.40f * sqrtf((float)REF_FFT / 2.0f);
    const size_t full = (size_t)F * REF_BINS;
    float *mx = malloc(sizeof(float) * F * MEL), *h = malloc(sizeof(float) * F * WH_MEL_DIM);
    float *hd = malloc(sizeof(float) * F * WH_MEL_DIM), *hbig = malloc(sizeof(float) * F * 2 * WH_MEL_DIM);
    float *f0_out = malloc(sizeof(float) * F * 2), *f0_hz = malloc(sizeof(float) * F), *uv = malloc(sizeof(float) * F);
    float *maps = malloc(sizeof(float) * F * WH_MAPS * WH_BANDS);
    float *harm = malloc(sizeof(float) * L), *noise = calloc((size_t)L, sizeof(float)), *mag = malloc(sizeof(float) * full);
    float *in = malloc(sizeof(float) * full * WH_IN), *x = malloc(sizeof(float) * full * WH_CH), *x2 = malloc(sizeof(float) * full * WH_CH);
    float *y = malloc(sizeof(float) * F * REF_LOW * WH_DEEP), *y2 = malloc(sizeof(float) * F * REF_LOW * WH_DEEP);
    float *d = malloc(sizeof(float) * (REF_BINS + 1) * WH_DEEP), *big = malloc(sizeof(float) * (REF_BINS + 1) * 2 * WH_DEEP);
    float *frame = fftwf_malloc(sizeof(float) * REF_FFT), *swap;
    fftwf_complex *spec = fftwf_malloc(sizeof(fftwf_complex) * REF_BINS);
    int rc = -1;
    if (!mx || !h || !hd || !hbig || !f0_out || !f0_hz || !uv || !maps || !harm || !noise || !mag || !in || !x || !x2 || !y || !y2 ||
        !d || !big || !frame || !spec)
        goto done;

    /* 1D ConvNeXt front-end: F0/UV and frequency-spread conditioning maps */
    for (size_t i = 0; i < (size_t)F * MEL; i++) mx[i] = (mel[i] + 5.0f) * 0.25f;
    conv1d(&w->mel_inp, mx, F, h);
    layer_norm(&w->mel_norm0, h, F, h);
    for (int i = 0; i < WH_MEL_BLOCKS; i++) {
        dwconv(&w->mel_blk[i].dw, h, F, hd);
        layer_norm(&w->mel_blk[i].norm, hd, F, hd);
        linear(&w->mel_blk[i].pw1, hd, F, hbig);
        gelu_all(hbig, (size_t)F * 2 * WH_MEL_DIM);
        linear(&w->mel_blk[i].pw2, hbig, F, hd);
        add_gated_rows(h, h, hd, w->mel_blk[i].gamma, F, WH_MEL_DIM);
    }
    layer_norm(&w->mel_norm, h, F, h);
    linear(&w->f0_head, h, F, f0_out);
    linear(&w->cond, h, F, maps);
    for (int t = 0; t < F; t++) {
        f0_hz[t] = wavehax_f0(f0_out[2 * t]);
        uv[t] = sigmoid(f0_out[2 * t + 1]);
    }

    /* Schroeder-phase 32-harmonic + Gaussian noise source; trig recurrence keeps exact parity at ~7x speed. */
    float cs_phi[WH_HARM], sn_phi[WH_HARM];
    for (int j = 0; j < WH_HARM; j++) {
        const double k = (double)(j + 1);
        const double phi = -M_PI * k * (k - 1.0) / (double)WH_HARM;
        const float inv = 1.0f / sqrtf((float)k);
        cs_phi[j] = (float)cos(phi) * inv;
        sn_phi[j] = (float)sin(phi) * inv;
    }
    const double scale = L > 1 ? (double)(F - 1) / (double)(L - 1) : 0.0;
    const double inv_sr = 1.0 / (double)SERCE_SR;
    const float f_lim = 0.48f * SERCE_SR;
    double cyc = 0.0;
    for (int s = 0; s < L; s++) {
        const double pos = scale * (double)s;
        int i0 = (int)pos;
        if (i0 > F - 1) i0 = F - 1;
        const int i1 = i0 < F - 1 ? i0 + 1 : i0;
        const float lam = (float)(pos - (double)i0);
        const float f = f0_hz[i0] * (1.0f - lam) + f0_hz[i1] * lam;
        const float u = uv[i0] * (1.0f - lam) + uv[i1] * lam;
        cyc += (double)f * inv_sr;
        if (cyc >= 1.0) cyc -= 1.0;
        const float theta = (float)(2.0 * M_PI * cyc);
        float s1, c1;
        sin_cos(theta, &s1, &c1);
        float ck = c1, sk = s1, sum = 0.0f;
        for (int j = 0; j < WH_HARM; j++) {
            if (f * (float)(j + 1) >= f_lim) break;
            sum += sk * cs_phi[j] + ck * sn_phi[j];
            const float nk = ck * c1 - sk * s1;
            sk = sk * c1 + ck * s1;
            ck = nk;
        }
        harm[s] = sum * (0.40f * u);
        if (rng) noise[s] = 0.40f * gauss(rng);
    }

    const float inv_unit = 1.0f / unit;
    for (int t = 0; t < F; t++) {
        float *it = in + (size_t)t * REF_BINS * WH_IN, *mt = mag + (size_t)t * REF_BINS, level = 0.0f;
        const float *mel_t = mel + (size_t)t * MEL, *map_t = maps + (size_t)t * WH_MAPS * WH_BANDS;
        for (int k = 0; k < REF_BINS; k++) {
            const float lm = tap(&w->mel_to_lin, mel_t, k) * w->prior_s[k] + w->prior_b[k];
#ifdef SERCE_SCALAR_KERNEL
            mt[k] = lm < -10.0f ? -10.0f : lm > 6.0f ? 6.0f : lm;
#else
            mt[k] = fminf(fmaxf(lm, -10.0f), 6.0f);
#endif
            level += mt[k];
        }
        level /= REF_BINS;
        stft_frame_plan(w->fwd, w->win, harm, L, t, frame, spec);
        for (int k = 0; k < REF_BINS; k++) {
            float *q = it + k * WH_IN;
            q[0] = spec[k][0] * inv_unit;
            q[1] = spec[k][1] * inv_unit;
            q[4] = (mt[k] - level) * 0.5f;
            q[5] = uv[t];
            q[6] = -1.0f + 2.0f * (float)k / (float)(REF_BINS - 1);
            for (int m = 0; m < WH_MAPS; m++) q[7 + m] = tap(&w->spread, map_t + m * WH_BANDS, k);
        }
        stft_frame_plan(w->fwd, w->win, noise, L, t, frame, spec);
        for (int k = 0; k < REF_BINS; k++) {
            it[k * WH_IN + 2] = spec[k][0] * inv_unit;
            it[k * WH_IN + 3] = spec[k][1] * inv_unit;
        }
    }

    for (int t = 0; t < F; t++) {
        float *xt = x + (size_t)t * REF_BINS * WH_CH;
        conv2_frame(&w->inp, in, F, REF_BINS, t, 2, 1, REF_BINS, xt);
        frame_norm(&w->inp_norm, xt, REF_BINS, WH_CH);
    }
    ref_block(&w->enc, x, F, REF_BINS, x2, d, big);
    swap = x, x = x2, x2 = swap;
    for (int t = 0; t < F; t++) conv2_stride2_frame(&w->low, x, REF_BINS, t, 2, REF_LOW, y + (size_t)t * REF_LOW * WH_DEEP, big);
    for (int i = 0; i < WH_MID; i++) {
        ref_block(&w->mid[i], y, F, REF_LOW, y2, d, big);
        swap = y, y = y2, y2 = swap;
    }
    for (int t = 0; t < F; t++) {
        frame_norm(&w->mid_norm, y + (size_t)t * REF_LOW * WH_DEEP, REF_LOW, WH_DEEP);
        conv2_frame(&w->high, y, F, REF_LOW, t, 1, 1, REF_LOW, d);
        add(x + (size_t)t * REF_BINS * WH_CH, d, REF_BINS * WH_CH);
    }
    ref_block(&w->dec, x, F, REF_BINS, x2, d, big);

    memset(wav, 0, sizeof(float) * (size_t)L);
    for (int t = 0; t < F; t++) {
        const float *it = in + (size_t)t * REF_BINS * WH_IN, *mt = mag + (size_t)t * REF_BINS;
        frame_norm(&w->out_norm, x2 + (size_t)t * REF_BINS * WH_CH, REF_BINS, WH_CH);
        conv2_frame(&w->out, x2, F, REF_BINS, t, 2, 1, REF_BINS, d);
        for (int k = 0; k < REF_BINS; k++) {
            const float *q = it + k * WH_IN, *c = d + k * 5;
            float gh = softplus_nn(c[2] + 0.5f);
            if (gh > 8.0f) gh = 8.0f;
            float gn = softplus_nn(c[3] + 0.5f - 1.5f * uv[t]);
            if (gn > 8.0f) gn = 8.0f;
            float lm = mt[k] + (4.0f * sigmoid_nn(c[4]) - 2.0f);
            lm = lm < -10.0f ? -10.0f : lm > 6.0f ? 6.0f : lm;
            const float m = expf_nn(lm) * (1.0f / REF_FFT);
            spec[k][0] = m * (q[0] * gh + q[2] * gn + c[0]);
            spec[k][1] = m * (q[1] * gh + q[3] * gn + c[1]);
        }
        fftwf_execute_dft_c2r(w->inv, spec, frame);
        const int start = t * SERCE_HOP - REF_FFT / 2;
        const int n0 = start < 0 ? -start : 0;
        const int n1 = start + REF_FFT > L ? L - start : REF_FFT;
        int n = n0;
#if defined(SERCE_SCALAR_KERNEL) && defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
        if (serce_vfp_vec && n1 - n0 >= 8) {
            serce_fma_vfpvec(wav + start + n0, frame + n0, w->win + n0, n1 - n0);
            n = n0 + ((n1 - n0) & ~7);
        }
#endif
        for (; n < n1; n++) wav[start + n] += frame[n] * w->win[n];
    }
    rc = 0;
done:
    free(mx), free(h), free(hd), free(hbig), free(f0_out), free(f0_hz), free(uv), free(maps);
    free(harm), free(noise), free(mag), free(in), free(x), free(x2), free(y), free(y2), free(d), free(big);
    fftwf_free(frame), fftwf_free(spec);
    return rc;
}

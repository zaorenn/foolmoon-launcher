/* Shared by the synthesizer (model.c) and the recognizer (asr.c): the SERCEW01 weight-file reader and the layer
 * kernels, as static inline functions so each model's loops compile with them in place. Row-major time x channels. */
#ifndef SERCE_NN_H
#define SERCE_NN_H

#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__arm__) && !defined(__ARM_NEON) && !defined(SERCE_SCALAR_KERNEL)
#define SERCE_SCALAR_KERNEL 1 /* VFP-only 32-bit ARM: GCC has no float vectors here; v8 below lives in memory */
#endif
#if defined(__arm__) && defined(__ARM_NEON) && !defined(SERCE_SCALAR_KERNEL)
#define SERCE_ARMV7_NEON 1
#include <arm_neon.h>
#endif

typedef struct {
    const float *w, *b;
    int in, out;
    uint8_t qtype;      /* 0=FP32, 2=S8_COL, 3=S6_COL */
    int out_pad;
    const int8_t *qw;
    const float *sw, *wcs;
} linear_t;  /* w: (in, out) */
typedef struct { const float *g, *b; int dim; } norm_t;
typedef struct { const float *w, *b; int k, in, out; } conv_t;  /* w: (k, in, out) */
typedef struct { const float *w, *b; int k, ch; } dwconv_t;     /* w: (k, ch) */

typedef struct {
    norm_t norm1, norm_c, norm2;
    linear_t qkv, proj, pw1, pw2, ffn1, ffn2;
    dwconv_t dw;
} enc_block_t;

/* ---------------------------------------------------------------- weight file */

typedef struct {
    const char *name;
    size_t name_len;
    int ndim;
    uint8_t dtype;
    uint32_t dims[4];
    size_t raw_bytes;
    unsigned char *raw;
    float *data;
} entry_t;

typedef struct {
    entry_t *e;
    uint32_t n;
    void **owned;
    uint32_t n_owned, cap_owned;
    int quant_req, is_fast_tr;
    char *err;
    size_t errlen;
    int failed;
} loader_t;

#include "qnn.h"

static inline entry_t *find_entry(loader_t *L, const char *name, int ndim, const uint32_t *want) {
    if (L->failed) return NULL;
    const size_t nl = strlen(name);
    for (uint32_t i = 0; i < L->n; i++) {
        entry_t *e = &L->e[i];
        if (e->name_len != nl || memcmp(e->name, name, nl) != 0) continue;
        int ok = e->ndim == ndim;
        for (int d = 0; ok && d < ndim; d++) ok = e->dims[d] == want[d];
        if (!ok) {
            snprintf(L->err, L->errlen, "tensor %s has an unexpected shape", name);
            L->failed = 1;
            return NULL;
        }
        return e;
    }
    snprintf(L->err, L->errlen, "weight file has no tensor %s", name);
    L->failed = 1;
    return NULL;
}

static inline size_t entry_count(const entry_t *e) {
    size_t c = 1;
    for (int d = 0; d < e->ndim; d++) c *= e->dims[d];
    return c;
}

static inline float *entry_as_f32(loader_t *L, entry_t *e, const char *name) {
    if (!e || L->failed) return NULL;
    if (e->data) return e->data;
    if (e->dtype == SERCE_DT_FP16) {
        const size_t cnt = entry_count(e);
        float *buf = serce_owned_alloc(L, sizeof(float) * cnt);
        if (!buf) return NULL;
        const uint16_t *src = (const uint16_t *)e->raw;
        for (size_t i = 0; i < cnt; i++) {
            uint16_t h;
            memcpy(&h, src + i, 2);
            buf[i] = serce_fp16_to_f32(h);
        }
        e->data = buf;
        return buf;
    }
    snprintf(L->err, L->errlen, "tensor %s is quantized", name);
    L->failed = 1;
    return NULL;
}

static inline float *need4(loader_t *L, const char *name, int ndim, uint32_t d0, uint32_t d1, uint32_t d2, uint32_t d3) {
    uint32_t want[4] = {d0, d1, d2, d3};
    return entry_as_f32(L, find_entry(L, name, ndim, want), name);
}

static inline float *need(loader_t *L, const char *name, int ndim, uint32_t d0, uint32_t d1, uint32_t d2) {
    return need4(L, name, ndim, d0, d1, d2, 0);
}

static inline int has_tensor(const loader_t *L, const char *name) {
    for (uint32_t i = 0; i < L->n; i++)
        if (L->e[i].name_len == strlen(name) && memcmp(L->e[i].name, name, L->e[i].name_len) == 0) return 1;
    return 0;
}

#if defined(SERCE_SCALAR_KERNEL)
#define SERCE_PACK_W 4
#elif defined(__AVX__) || defined(__aarch64__)
#define SERCE_PACK_W 16
#else
#define SERCE_PACK_W 8
#endif

/* Repack row-major (in, out) weights into descending column panels: width SERCE_PACK_W, then 8 (when PACK_W==16),
 * then 4, then out&3. Panel starting at column o with width pw has row i at w + o*in + i*pw. */
static inline int pack_w_inplace(float *w, int in, int out) {
    if (out < 4 || in <= 0) return 0;
    float *tmp = malloc(sizeof(float) * (size_t)in * (size_t)out);
    if (!tmp) return -1;
    float *dst = tmp;
    int o = 0;
#if SERCE_PACK_W == 16
    for (; o + 16 <= out; o += 16)
        for (int i = 0; i < in; i++, dst += 16) memcpy(dst, w + (size_t)i * out + o, 16 * sizeof(float));
#endif
#if SERCE_PACK_W >= 8
    for (; o + 8 <= out; o += 8)
        for (int i = 0; i < in; i++, dst += 8) memcpy(dst, w + (size_t)i * out + o, 8 * sizeof(float));
#endif
    for (; o + 4 <= out; o += 4)
        for (int i = 0; i < in; i++, dst += 4) memcpy(dst, w + (size_t)i * out + o, 4 * sizeof(float));
    const int rem = out - o;
    if (rem > 0)
        for (int i = 0; i < in; i++, dst += rem) memcpy(dst, w + (size_t)i * out + o, (size_t)rem * sizeof(float));
    memcpy(w, tmp, sizeof(float) * (size_t)in * (size_t)out);
    free(tmp);
    return 0;
}

static inline void get_linear(loader_t *L, linear_t *l, const char *p, int in, int out) {
    char n[96];
    snprintf(n, sizeof n, "%s.w", p);
    uint32_t want[2] = {(uint32_t)in, (uint32_t)out};
    entry_t *e = find_entry(L, n, 2, want);
    memset(l, 0, sizeof *l);
    l->in = in;
    l->out = out;
    if (!L->failed && e) {
        if (e->dtype == SERCE_DT_S8_COL || e->dtype == SERCE_DT_S6_COL) {
            const size_t cnt = (size_t)in * (size_t)out;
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
                serce_pack_q_matrix(L, wq, sw, in, out, e->dtype, l);
                free(wq);
                free(sw);
            }
        } else {
            float *w = entry_as_f32(L, e, n);
            const uint8_t qpol = L->quant_req ? serce_quant_policy(p, in, out, L->is_fast_tr) : SERCE_DT_FP32;
            if (!L->failed && w && qpol != SERCE_DT_FP32) {
                serce_quantize_and_pack(L, w, in, out, qpol, l);
            } else if (!L->failed && w) {
                if (pack_w_inplace(w, in, out) != 0) {
                    snprintf(L->err, L->errlen, "out of memory");
                    L->failed = 1;
                }
                l->w = w;
            }
        }
    }
    snprintf(n, sizeof n, "%s.b", p);
    l->b = need(L, n, 1, out, 0, 0);
}

static inline void get_norm(loader_t *L, norm_t *x, const char *p, int dim) {
    char n[96];
    snprintf(n, sizeof n, "%s.g", p);
    x->g = need(L, n, 1, dim, 0, 0);
    snprintf(n, sizeof n, "%s.b", p);
    x->b = need(L, n, 1, dim, 0, 0);
    x->dim = dim;
}

static inline void get_conv(loader_t *L, conv_t *c, const char *p, int k, int in, int out) {
    char n[96];
    snprintf(n, sizeof n, "%s.w", p);
    float *w = need(L, n, 3, k, in, out);
    if (!L->failed && w)
        for (int j = 0; j < k; j++)
            if (pack_w_inplace(w + (size_t)j * in * out, in, out) != 0) {
                snprintf(L->err, L->errlen, "out of memory");
                L->failed = 1;
                break;
            }
    c->w = w;
    snprintf(n, sizeof n, "%s.b", p);
    c->b = need(L, n, 1, out, 0, 0);
    c->k = k;
    c->in = in;
    c->out = out;
}

static inline void get_dw(loader_t *L, dwconv_t *c, const char *p, int k, int ch) {
    char n[96];
    snprintf(n, sizeof n, "%s.w", p);
    c->w = need(L, n, 2, k, ch, 0);
    snprintf(n, sizeof n, "%s.b", p);
    c->b = need(L, n, 1, ch, 0, 0);
    c->k = k;
    c->ch = ch;
}

/* main.py's ConformerLiteBlock */
static inline void get_enc_block(loader_t *L, enc_block_t *b, const char *p, int dim, int kernel, int ffn) {
    char n[72];
#define P(s) (snprintf(n, sizeof n, "%s." s, p), n)
    get_norm(L, &b->norm1, P("norm1"), dim);
    get_linear(L, &b->qkv, P("qkv"), dim, 3 * dim);
    get_linear(L, &b->proj, P("proj"), dim, dim);
    get_norm(L, &b->norm_c, P("norm_c"), dim);
    get_linear(L, &b->pw1, P("pw1"), dim, 2 * dim);
    get_dw(L, &b->dw, P("dw"), kernel, dim);
    get_linear(L, &b->pw2, P("pw2"), dim, dim);
    get_norm(L, &b->norm2, P("norm2"), dim);
    get_linear(L, &b->ffn1, P("ffn1"), dim, ffn);
    get_linear(L, &b->ffn2, P("ffn2"), ffn, dim);
#undef P
}

static inline int parse_entries(loader_t *L, unsigned char *buf, size_t len) {
    if (len < 12) {
        snprintf(L->err, L->errlen, "not a Serce weight file (bad magic)");
        return -1;
    }
    const int is_v2 = memcmp(buf, "SERCEW02", 8) == 0;
    if (!is_v2 && memcmp(buf, "SERCEW01", 8) != 0) {
        snprintf(L->err, L->errlen, "not a Serce weight file (bad magic)");
        return -1;
    }
    memcpy(&L->n, buf + 8, 4);
    if (L->n == 0 || L->n > 100000 || !(L->e = calloc(L->n, sizeof *L->e))) {
        snprintf(L->err, L->errlen, "bad tensor count");
        return -1;
    }
    size_t pos = 12;
    for (uint32_t i = 0; i < L->n; i++) {
        entry_t *e = &L->e[i];
        uint16_t nl;
        if (len - pos < 2) goto truncated;
        memcpy(&nl, buf + pos, 2);
        pos += 2;
        if (len - pos < (size_t)nl + 1 + (size_t)is_v2) goto truncated;
        e->name = (const char *)buf + pos;
        e->name_len = nl;
        pos += nl;
        e->ndim = buf[pos++];
        e->dtype = is_v2 ? buf[pos++] : SERCE_DT_FP32;
        if (e->ndim < 1 || e->ndim > 4 || e->dtype > SERCE_DT_S6_COL || len - pos < 4u * e->ndim) goto truncated;
        size_t count = 1;
        for (int d = 0; d < e->ndim; d++) {
            memcpy(&e->dims[d], buf + pos, 4);
            pos += 4;
            if (e->dims[d] == 0 || e->dims[d] > SIZE_MAX / count) goto truncated;
            count *= e->dims[d];
        }
        size_t pad = (4 - (pos & 3)) & 3;
        if (pad > len - pos) goto truncated;
        pos += pad;
        size_t raw_bytes = 0;
        if (e->dtype == SERCE_DT_FP32) {
            if (count > (len - pos) / 4) goto truncated;
            raw_bytes = count * 4;
        } else if (e->dtype == SERCE_DT_FP16) {
            if (count > (len - pos) / 2) goto truncated;
            raw_bytes = count * 2;
        } else {
            if (e->ndim < 2) goto truncated;
            const size_t out_dim = e->dims[e->ndim - 1];
            const size_t data_bytes = e->dtype == SERCE_DT_S8_COL ? count : ((count > (SIZE_MAX - 7) / 6) ? SIZE_MAX : (count * 6 + 7) / 8);
            if (data_bytes > len - pos || out_dim > (len - pos - data_bytes) / 4) goto truncated;
            raw_bytes = data_bytes + out_dim * 4;
        }
        e->raw = buf + pos;
        e->raw_bytes = raw_bytes;
        e->data = e->dtype == SERCE_DT_FP32 ? (float *)(buf + pos) : NULL;
        pos += raw_bytes;
    }
    return 0;
truncated:
    snprintf(L->err, L->errlen, "weight file is truncated or corrupt");
    return -1;
}

/* ---------------------------------------------------------------- kernels (row-major, time x channels) */

/* 32-bit ARM hands every denormal to a slow trap handler unless its FPU flushes them to zero ("RunFast": flush to zero,
 * default NaN). Per thread, so each entry point calls this. */
static inline void fast_floats(void) {
#if defined(__arm__) && defined(__ARM_FP)
    uint32_t fpscr;
    __asm__ __volatile__("vmrs %0, fpscr" : "=r"(fpscr));
    __asm__ __volatile__("vmsr fpscr, %0" : : "r"(fpscr | 3u << 24));
#endif
}

/* Eight or four floats at any address; the compiler splits them where the CPU's vectors are shorter. */
typedef float v8 __attribute__((vector_size(32), aligned(4), may_alias));
typedef float v4 __attribute__((vector_size(16), aligned(4), may_alias));

#ifdef SERCE_SCALAR_KERNEL
#define SERCE_VECTORS 0

extern int serce_vfp_vec;

static const float serce_zeros4[4] = {0.0f, 0.0f, 0.0f, 0.0f};

#if defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
void serce_mul_panel_4x4_vfpvec(const float *restrict xp, const float *restrict w, int n, float *restrict y,
                                int y_stride_bytes, int groups, const float *restrict init);
void serce_dwconv_row_vfpvec(const float *b, const float *w, const float *x, int K, int C, int x_stride_bytes, float *y);
void serce_norm_vfpvec(const float *x, int T, int dim, const float *g, const float *b, float *y);
void serce_attn_av_vfpvec(const float *p, const float *v, int v_stride_bytes, int n, int hd, float *out);
void serce_dw7_strip2_vfpvec(const float *w_s0, const float *x_base, int s_cnt, int pair_cnt, int ch_bytes,
                             int row_bytes, float *d_base);
void serce_frame_norm_vfpvec(float *x, int F, int ch, const float *g, const float *b);
void serce_add_gated_vfpvec(float *y, const float *x, const float *d, const float *g, int F, int ch);
void serce_gelu_vfpvec(float *x, size_t n);
void serce_pack_x4_arm(const float *x0, const float *x1, const float *x2, const float *x3, int n, float *dst);
void serce_add_vfpvec(float *x, const float *y, size_t n);
void serce_mul_vfpvec(float *dst, const float *a, const float *b, int n);
void serce_fma_vfpvec(float *dst, const float *a, const float *b, int n);
#endif

/* y[4*g..4*g+3][0..3] = (init ? init : y) + xp[g] * w for `groups` 4-row panels and 4 packed output columns. */
static inline void mul_panel_4x4_scalar(const float *restrict xp, const float *restrict w, int n, float *restrict y, int out,
                                        int groups, const float *restrict init) {
    for (int g = 0; g < groups; g++) {
        const float *xg = xp + (size_t)g * n * 4, *wp = w;
        float *y0 = y + (size_t)(g * 4) * out, *y1 = y0 + out, *y2 = y1 + out, *y3 = y2 + out;
        float a0, a1, a2, a3, b0, b1, b2, b3, c0, c1, c2, c3, d0, d1, d2, d3;
        if (init) {
            a0 = b0 = c0 = d0 = init[0];
            a1 = b1 = c1 = d1 = init[1];
            a2 = b2 = c2 = d2 = init[2];
            a3 = b3 = c3 = d3 = init[3];
        } else {
            a0 = y0[0], a1 = y0[1], a2 = y0[2], a3 = y0[3];
            b0 = y1[0], b1 = y1[1], b2 = y1[2], b3 = y1[3];
            c0 = y2[0], c1 = y2[1], c2 = y2[2], c3 = y2[3];
            d0 = y3[0], d1 = y3[1], d2 = y3[2], d3 = y3[3];
        }
        for (int i = 0; i < n; i++, xg += 4, wp += 4) {
            const float x0 = xg[0], x1 = xg[1], x2 = xg[2], x3 = xg[3];
            const float w0 = wp[0], w1 = wp[1], w2 = wp[2], w3 = wp[3];
            a0 += x0 * w0, a1 += x0 * w1, a2 += x0 * w2, a3 += x0 * w3;
            b0 += x1 * w0, b1 += x1 * w1, b2 += x1 * w2, b3 += x1 * w3;
            c0 += x2 * w0, c1 += x2 * w1, c2 += x2 * w2, c3 += x2 * w3;
            d0 += x3 * w0, d1 += x3 * w1, d2 += x3 * w2, d3 += x3 * w3;
        }
        y0[0] = a0, y0[1] = a1, y0[2] = a2, y0[3] = a3;
        y1[0] = b0, y1[1] = b1, y1[2] = b2, y1[3] = b3;
        y2[0] = c0, y2[1] = c1, y2[2] = c2, y2[3] = c3;
        y3[0] = d0, y3[1] = d1, y3[2] = d2, y3[3] = d3;
    }
}

static inline void mul_panel_4x4(const float *restrict xp, const float *restrict w, int n, float *restrict y, int out,
                                 int groups, const float *restrict init) {
#if defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
    if (serce_vfp_vec) {
        serce_mul_panel_4x4_vfpvec(xp, w, n, y, out * (int)sizeof(float), groups, init);
        return;
    }
#endif
    mul_panel_4x4_scalar(xp, w, n, y, out, groups, init);
}

/* y = (bias ? bias : (init_zero ? 0 : y)) + x[:, 0:in] * w[w_i0:w_i0+in, :] where w is pre-packed into
 * (out/4, w_in, 4) plus (w_in, out%4). M_BLK=40, K_BLK=64 (10 KB xp + 1 KB W panel) stays inside Pi 1's 16 KB L1D. */
static inline void linear_packed_add(const float *restrict w, int w_in, int w_i0, int in, int out, const float *restrict x, int T,
                                     float *restrict y, const float *restrict bias, int init_zero) {
    if (T <= 0 || in <= 0 || out <= 0) return;
    const int full = out & ~3, rem = out & 3;
    if (T == 1) {
        for (int o = 0; o < full; o += 4) {
            const float *wp = w + ((size_t)(o / 4) * w_in + w_i0) * 4;
            float a0, a1, a2, a3;
            if (bias) {
                a0 = bias[o], a1 = bias[o + 1], a2 = bias[o + 2], a3 = bias[o + 3];
            } else if (init_zero) {
                a0 = a1 = a2 = a3 = 0.0f;
            } else {
                a0 = y[o], a1 = y[o + 1], a2 = y[o + 2], a3 = y[o + 3];
            }
            for (int i = 0; i < in; i++, wp += 4) {
                const float xi = x[i];
                a0 += xi * wp[0], a1 += xi * wp[1], a2 += xi * wp[2], a3 += xi * wp[3];
            }
            y[o] = a0, y[o + 1] = a1, y[o + 2] = a2, y[o + 3] = a3;
        }
        if (rem > 0) {
            if (bias)
                for (int k = 0; k < rem; k++) y[full + k] = bias[full + k];
            else if (init_zero)
                for (int k = 0; k < rem; k++) y[full + k] = 0.0f;
            const float *wt = w + (size_t)full * w_in + (size_t)w_i0 * rem;
            for (int i = 0; i < in; i++, wt += rem) {
                const float xi = x[i];
                for (int k = 0; k < rem; k++) y[full + k] += xi * wt[k];
            }
        }
        return;
    }
    enum { M_BLK = 40, K_BLK = 64 };
    _Alignas(8) float xp[M_BLK * K_BLK];
    _Alignas(8) float tail_y[16];
    for (int t0 = 0; t0 < T; t0 += M_BLK) {
        const int rows = T - t0 < M_BLK ? T - t0 : M_BLK;
        const int full_g = rows / 4, rem_r = rows & 3;
        for (int i0 = 0; i0 < in; i0 += K_BLK) {
            const int n = in - i0 < K_BLK ? in - i0 : K_BLK;
            const int first_k = (i0 == 0);
            float *dst = xp;
            for (int g = 0; g < full_g; g++) {
                const float *x0 = x + (size_t)(t0 + g * 4) * in + i0;
                const float *x1 = x0 + in, *x2 = x1 + in, *x3 = x2 + in;
#if defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
                serce_pack_x4_arm(x0, x1, x2, x3, n, dst);
                dst += (size_t)n * 4;
#else
                for (int i = 0; i < n; i++, dst += 4) {
                    dst[0] = x0[i];
                    dst[1] = x1[i];
                    dst[2] = x2[i];
                    dst[3] = x3[i];
                }
#endif
            }
            if (rem_r > 0) {
                const float *xr = x + (size_t)(t0 + full_g * 4) * in + i0;
                for (int i = 0; i < n; i++, dst += 4) {
                    dst[0] = xr[i];
                    dst[1] = rem_r > 1 ? xr[in + i] : 0.0f;
                    dst[2] = rem_r > 2 ? xr[2 * in + i] : 0.0f;
                    dst[3] = 0.0f;
                }
            }
            for (int o = 0; o < full; o += 4) {
                const float *wp = w + ((size_t)(o / 4) * w_in + w_i0 + i0) * 4;
                const float *init = first_k ? (bias ? bias + o : (init_zero ? serce_zeros4 : NULL)) : NULL;
                if (full_g > 0) mul_panel_4x4(xp, wp, n, y + (size_t)t0 * out + o, out, full_g, init);
                if (rem_r > 0) {
                    float *yr = y + (size_t)(t0 + full_g * 4) * out + o;
                    if (!init) {
                        for (int r = 0; r < rem_r; r++) memcpy(tail_y + r * 4, yr + (size_t)r * out, 4 * sizeof(float));
                        memset(tail_y + rem_r * 4, 0, (size_t)(4 - rem_r) * 4 * sizeof(float));
                    }
                    mul_panel_4x4(xp + (size_t)full_g * n * 4, wp, n, tail_y, 4, 1, init);
                    for (int r = 0; r < rem_r; r++) memcpy(yr + (size_t)r * out, tail_y + r * 4, 4 * sizeof(float));
                }
            }
            if (rem > 0) {
                const float *wt = w + (size_t)full * w_in + (size_t)(w_i0 + i0) * rem;
                for (int t = 0; t < rows; t++) {
                    const float *xt = x + (size_t)(t0 + t) * in + i0;
                    float *yt = y + (size_t)(t0 + t) * out + full;
                    if (first_k) {
                        if (bias)
                            for (int k = 0; k < rem; k++) yt[k] = bias[full + k];
                        else if (init_zero)
                            for (int k = 0; k < rem; k++) yt[k] = 0.0f;
                    }
                    for (int i = 0; i < n; i++) {
                        const float xi = xt[i];
                        for (int k = 0; k < rem; k++) yt[k] += xi * wt[i * rem + k];
                    }
                }
            }
        }
    }
}

static inline void linear_packed_zero(const float *restrict w, int w_in, int w_i0, int in, int out, const float *restrict x, int T,
                                      float *restrict y) {
    linear_packed_add(w, w_in, w_i0, in, out, x, T, y, NULL, 1);
}

/* y += x w for unpacked row-major w: (in, out), used by conv2_t and cross_attention. */
static inline void linear_add(const float *restrict w, int in, int out, const float *restrict x, int T, float *restrict y) {
    if (T <= 0 || in <= 0 || out <= 0) return;
    const int full = out & ~3, rem = out & 3;
    if (T == 1) {
        for (int o = 0; o < full; o += 4) {
            float a0 = y[o], a1 = y[o + 1], a2 = y[o + 2], a3 = y[o + 3];
            for (int i = 0; i < in; i++) {
                const float xi = x[i], *wr = w + (size_t)i * out + o;
                a0 += xi * wr[0], a1 += xi * wr[1], a2 += xi * wr[2], a3 += xi * wr[3];
            }
            y[o] = a0, y[o + 1] = a1, y[o + 2] = a2, y[o + 3] = a3;
        }
        if (rem > 0) {
            for (int i = 0; i < in; i++) {
                const float xi = x[i], *wr = w + (size_t)i * out + full;
                for (int k = 0; k < rem; k++) y[full + k] += xi * wr[k];
            }
        }
        return;
    }
    enum { M_BLK = 40, K_BLK = 64 };
    _Alignas(8) float xp[M_BLK * K_BLK];
    _Alignas(8) float wpack[K_BLK * 4];
    _Alignas(8) float tail_y[16];
    for (int t0 = 0; t0 < T; t0 += M_BLK) {
        const int rows = T - t0 < M_BLK ? T - t0 : M_BLK;
        const int full_g = rows / 4, rem_r = rows & 3;
        for (int i0 = 0; i0 < in; i0 += K_BLK) {
            const int n = in - i0 < K_BLK ? in - i0 : K_BLK;
            float *dst = xp;
            for (int g = 0; g < full_g; g++) {
                const float *x0 = x + (size_t)(t0 + g * 4) * in + i0;
                const float *x1 = x0 + in, *x2 = x1 + in, *x3 = x2 + in;
#if defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
                serce_pack_x4_arm(x0, x1, x2, x3, n, dst);
                dst += (size_t)n * 4;
#else
                for (int i = 0; i < n; i++, dst += 4) {
                    dst[0] = x0[i];
                    dst[1] = x1[i];
                    dst[2] = x2[i];
                    dst[3] = x3[i];
                }
#endif
            }
            if (rem_r > 0) {
                const float *xr = x + (size_t)(t0 + full_g * 4) * in + i0;
                for (int i = 0; i < n; i++, dst += 4) {
                    dst[0] = xr[i];
                    dst[1] = rem_r > 1 ? xr[in + i] : 0.0f;
                    dst[2] = rem_r > 2 ? xr[2 * in + i] : 0.0f;
                    dst[3] = 0.0f;
                }
            }
            for (int o = 0; o < full; o += 4) {
                for (int i = 0; i < n; i++) memcpy(wpack + i * 4, w + (size_t)(i0 + i) * out + o, 4 * sizeof(float));
                if (full_g > 0) mul_panel_4x4(xp, wpack, n, y + (size_t)t0 * out + o, out, full_g, NULL);
                if (rem_r > 0) {
                    float *yr = y + (size_t)(t0 + full_g * 4) * out + o;
                    for (int r = 0; r < rem_r; r++) memcpy(tail_y + r * 4, yr + (size_t)r * out, 4 * sizeof(float));
                    memset(tail_y + rem_r * 4, 0, (size_t)(4 - rem_r) * 4 * sizeof(float));
                    mul_panel_4x4(xp + (size_t)full_g * n * 4, wpack, n, tail_y, 4, 1, NULL);
                    for (int r = 0; r < rem_r; r++) memcpy(yr + (size_t)r * out, tail_y + r * 4, 4 * sizeof(float));
                }
            }
            if (rem > 0) {
                for (int t = 0; t < rows; t++) {
                    const float *xt = x + (size_t)(t0 + t) * in + i0;
                    float *yt = y + (size_t)(t0 + t) * out + full;
                    for (int i = 0; i < n; i++) {
                        const float xi = xt[i], *wr = w + (size_t)(i0 + i) * out + full;
                        for (int k = 0; k < rem; k++) yt[k] += xi * wr[k];
                    }
                }
            }
        }
    }
}

#else
#define SERCE_VECTORS 1

#if defined(__AVX__)
#define SERCE_VEC_W 8
typedef v8 serce_vec_t;
#elif defined(__aarch64__)
#define SERCE_VEC_W 4
typedef v4 serce_vec_t;
#else
#define SERCE_VEC_W 4
typedef v4 serce_vec_t;
#endif

static inline float hsum_v4(v4 v) { return (v[0] + v[1]) + (v[2] + v[3]); }

static inline float hsum_vec(serce_vec_t v) {
#if SERCE_VEC_W == 8
    return ((v[0] + v[1]) + (v[2] + v[3])) + ((v[4] + v[5]) + (v[6] + v[7]));
#else
    return (v[0] + v[1]) + (v[2] + v[3]);
#endif
}

static inline float hmax_vec(serce_vec_t v) {
#if SERCE_VEC_W == 8
    const float m0 = v[0] > v[1] ? v[0] : v[1], m1 = v[2] > v[3] ? v[2] : v[3];
    const float m2 = v[4] > v[5] ? v[4] : v[5], m3 = v[6] > v[7] ? v[6] : v[7];
    const float m01 = m0 > m1 ? m0 : m1, m23 = m2 > m3 ? m2 : m3;
    return m01 > m23 ? m01 : m23;
#else
    const float m0 = v[0] > v[1] ? v[0] : v[1], m1 = v[2] > v[3] ? v[2] : v[3];
    return m0 > m1 ? m0 : m1;
#endif
}

#if defined(SERCE_ARMV7_NEON)
static inline float max_f32(const float *p, int n) {
    if (n <= 0) return -INFINITY;
    int i = 0;
    float best = -INFINITY;
    if (n >= 4) {
        float32x4_t mv = vld1q_f32(p);
        for (i = 4; i + 4 <= n; i += 4) mv = vmaxq_f32(mv, vld1q_f32(p + i));
        const float32x2_t m2 = vmax_f32(vget_low_f32(mv), vget_high_f32(mv));
        best = vget_lane_f32(vpmax_f32(m2, m2), 0);
    }
    for (; i < n; i++)
        if (p[i] > best) best = p[i];
    return best;
}

static inline float sum_f32(const float *p, int n) {
    float32x4_t sv = vdupq_n_f32(0.0f);
    int i = 0;
    for (; i + 4 <= n; i += 4) sv = vaddq_f32(sv, vld1q_f32(p + i));
    const float32x2_t s2 = vadd_f32(vget_low_f32(sv), vget_high_f32(sv));
    float s = vget_lane_f32(vpadd_f32(s2, s2), 0);
    for (; i < n; i++) s += p[i];
    return s;
}
#else
static inline float max_f32(const float *p, int n) {
    if (n <= 0) return -INFINITY;
    int i = 0;
    float best = -INFINITY;
    if (n >= SERCE_VEC_W) {
        serce_vec_t mv = *(const serce_vec_t *)p;
        for (i = SERCE_VEC_W; i + SERCE_VEC_W <= n; i += SERCE_VEC_W) {
            const serce_vec_t xv = *(const serce_vec_t *)(p + i);
            for (int k = 0; k < SERCE_VEC_W; k++) mv[k] = xv[k] > mv[k] ? xv[k] : mv[k];
        }
        best = hmax_vec(mv);
    }
    for (; i < n; i++)
        if (p[i] > best) best = p[i];
    return best;
}

static inline float sum_f32(const float *p, int n) {
    serce_vec_t sv = {0};
    int i = 0;
    for (; i + SERCE_VEC_W <= n; i += SERCE_VEC_W) sv += *(const serce_vec_t *)(p + i);
    float s = hsum_vec(sv);
    for (; i < n; i++) s += p[i];
    return s;
}
#endif

/* Packed GEMM micro-kernel over `rows` (1..6) rows of unpacked x and contiguous panel w (in x wide*VW). */
#define MUL_PANEL_DIR(name, vec, wide)                                                                                         \
    static inline __attribute__((always_inline)) void name(const float *restrict x, int x_stride, const float *restrict wp,    \
                                                           int n, float *restrict y, int out, int rows,                        \
                                                           const float *restrict init, int init_zero) {                        \
        vec s[6][wide];                                                                                                        \
        if (init) {                                                                                                            \
            vec bv[wide];                                                                                                      \
            for (int k = 0; k < wide; k++) bv[k] = ((const vec *)init)[k];                                                     \
            for (int r = 0; r < rows; r++)                                                                                     \
                for (int k = 0; k < wide; k++) s[r][k] = bv[k];                                                                \
        } else if (init_zero) {                                                                                                \
            for (int r = 0; r < rows; r++)                                                                                     \
                for (int k = 0; k < wide; k++) s[r][k] = (vec){0};                                                             \
        } else {                                                                                                               \
            for (int r = 0; r < rows; r++) {                                                                                   \
                const float *yr = y + (size_t)r * out;                                                                         \
                for (int k = 0; k < wide; k++) s[r][k] = ((const vec *)yr)[k];                                                 \
            }                                                                                                                  \
        }                                                                                                                      \
        for (int i = 0; i < n; i++, wp += (wide) * (int)(sizeof(vec) / sizeof(float))) {                                       \
            vec wv[wide];                                                                                                      \
            for (int k = 0; k < wide; k++) wv[k] = ((const vec *)wp)[k];                                                       \
            for (int r = 0; r < rows; r++) {                                                                                   \
                const float xr = x[(size_t)r * x_stride + i];                                                                  \
                for (int k = 0; k < wide; k++) s[r][k] += xr * wv[k];                                                          \
            }                                                                                                                  \
        }                                                                                                                      \
        for (int r = 0; r < rows; r++) {                                                                                       \
            float *yr = y + (size_t)r * out;                                                                                   \
            for (int k = 0; k < wide; k++) ((vec *)yr)[k] = s[r][k];                                                           \
        }                                                                                                                      \
    }

/* T == 1 GEMV micro-kernel: unroll by 4 with independent accumulators to hide FMA latency. */
#define GEMV_PANEL(name, vec, wide)                                                                                            \
    static inline __attribute__((always_inline)) void name(const float *restrict x, const float *restrict wp, int in,          \
                                                           float *restrict y, const float *restrict init, int init_zero) {     \
        enum { VW = (int)(sizeof(vec) / sizeof(float)), PW = (wide) * VW };                                                    \
        vec s0[wide], s1[wide], s2[wide], s3[wide];                                                                            \
        if (init)                                                                                                              \
            for (int k = 0; k < wide; k++) s0[k] = ((const vec *)init)[k];                                                     \
        else if (init_zero)                                                                                                    \
            for (int k = 0; k < wide; k++) s0[k] = (vec){0};                                                                   \
        else                                                                                                                   \
            for (int k = 0; k < wide; k++) s0[k] = ((const vec *)y)[k];                                                        \
        for (int k = 0; k < wide; k++) s1[k] = s2[k] = s3[k] = (vec){0};                                                       \
        int i = 0;                                                                                                             \
        for (; i + 4 <= in; i += 4, wp += 4 * PW) {                                                                            \
            const float x0 = x[i], x1 = x[i + 1], x2 = x[i + 2], x3 = x[i + 3];                                                \
            for (int k = 0; k < wide; k++) {                                                                                   \
                s0[k] += x0 * ((const vec *)(wp + 0 * PW))[k];                                                                 \
                s1[k] += x1 * ((const vec *)(wp + 1 * PW))[k];                                                                 \
                s2[k] += x2 * ((const vec *)(wp + 2 * PW))[k];                                                                 \
                s3[k] += x3 * ((const vec *)(wp + 3 * PW))[k];                                                                 \
            }                                                                                                                  \
        }                                                                                                                      \
        for (; i < in; i++, wp += PW) {                                                                                        \
            const float x0 = x[i];                                                                                             \
            for (int k = 0; k < wide; k++) s0[k] += x0 * ((const vec *)wp)[k];                                                 \
        }                                                                                                                      \
        for (int k = 0; k < wide; k++) ((vec *)y)[k] = (s0[k] + s1[k]) + (s2[k] + s3[k]);                                      \
    }

#if defined(__AVX__)
#define SERCE_MAIN_WIDE 2
#elif defined(__aarch64__)
#define SERCE_MAIN_WIDE 4
#else
#define SERCE_MAIN_WIDE 2
#endif

#if defined(SERCE_ARMV7_NEON)
/* Explicit ARMv7 NEON FP32 micro-kernels (GCC ignores vector_size(16) without -ffast-math). */
static inline __attribute__((always_inline)) void mul_dir_main(const float *restrict x, int x_stride, const float *restrict wp,
                                                               int n, float *restrict y, int out, int rows,
                                                               const float *restrict init, int init_zero) {
    float32x4_t s[6][2];
    if (init) {
        const float32x4_t b0 = vld1q_f32(init), b1 = vld1q_f32(init + 4);
        for (int r = 0; r < rows; r++) s[r][0] = b0, s[r][1] = b1;
    } else if (init_zero) {
        const float32x4_t z = vdupq_n_f32(0.0f);
        for (int r = 0; r < rows; r++) s[r][0] = z, s[r][1] = z;
    } else {
        for (int r = 0; r < rows; r++) {
            const float *yr = y + (size_t)r * out;
            s[r][0] = vld1q_f32(yr), s[r][1] = vld1q_f32(yr + 4);
        }
    }
    for (int i = 0; i < n; i++, wp += 8) {
        const float32x4_t w0 = vld1q_f32(wp), w1 = vld1q_f32(wp + 4);
        for (int r = 0; r < rows; r++) {
            const float32x2_t xv = vld1_dup_f32(x + (size_t)r * x_stride + i);
            s[r][0] = vmlaq_lane_f32(s[r][0], w0, xv, 0);
            s[r][1] = vmlaq_lane_f32(s[r][1], w1, xv, 0);
        }
    }
    for (int r = 0; r < rows; r++) {
        float *yr = y + (size_t)r * out;
        vst1q_f32(yr, s[r][0]);
        vst1q_f32(yr + 4, s[r][1]);
    }
}

static inline __attribute__((always_inline)) void gemv_main(const float *restrict x, const float *restrict wp, int in,
                                                            float *restrict y, const float *restrict init, int init_zero) {
    float32x4_t s00 = init ? vld1q_f32(init) : (init_zero ? vdupq_n_f32(0.0f) : vld1q_f32(y));
    float32x4_t s01 = init ? vld1q_f32(init + 4) : (init_zero ? vdupq_n_f32(0.0f) : vld1q_f32(y + 4));
    float32x4_t s10 = vdupq_n_f32(0.0f), s11 = s10, s20 = s10, s21 = s10, s30 = s10, s31 = s10;
    int i = 0;
    for (; i + 4 <= in; i += 4, wp += 32) {
        const float32x2_t x0 = vld1_dup_f32(x + i), x1 = vld1_dup_f32(x + i + 1);
        const float32x2_t x2 = vld1_dup_f32(x + i + 2), x3 = vld1_dup_f32(x + i + 3);
        s00 = vmlaq_lane_f32(s00, vld1q_f32(wp + 0), x0, 0);  s01 = vmlaq_lane_f32(s01, vld1q_f32(wp + 4), x0, 0);
        s10 = vmlaq_lane_f32(s10, vld1q_f32(wp + 8), x1, 0);  s11 = vmlaq_lane_f32(s11, vld1q_f32(wp + 12), x1, 0);
        s20 = vmlaq_lane_f32(s20, vld1q_f32(wp + 16), x2, 0); s21 = vmlaq_lane_f32(s21, vld1q_f32(wp + 20), x2, 0);
        s30 = vmlaq_lane_f32(s30, vld1q_f32(wp + 24), x3, 0); s31 = vmlaq_lane_f32(s31, vld1q_f32(wp + 28), x3, 0);
    }
    for (; i < in; i++, wp += 8) {
        const float32x2_t x0 = vld1_dup_f32(x + i);
        s00 = vmlaq_lane_f32(s00, vld1q_f32(wp), x0, 0);
        s01 = vmlaq_lane_f32(s01, vld1q_f32(wp + 4), x0, 0);
    }
    vst1q_f32(y, vaddq_f32(vaddq_f32(s00, s10), vaddq_f32(s20, s30)));
    vst1q_f32(y + 4, vaddq_f32(vaddq_f32(s01, s11), vaddq_f32(s21, s31)));
}

static inline __attribute__((always_inline)) void mul_dir_w4(const float *restrict x, int x_stride, const float *restrict wp,
                                                             int n, float *restrict y, int out, int rows,
                                                             const float *restrict init, int init_zero) {
    float32x4_t s[6];
    if (init) {
        const float32x4_t b0 = vld1q_f32(init);
        for (int r = 0; r < rows; r++) s[r] = b0;
    } else if (init_zero) {
        const float32x4_t z = vdupq_n_f32(0.0f);
        for (int r = 0; r < rows; r++) s[r] = z;
    } else {
        for (int r = 0; r < rows; r++) s[r] = vld1q_f32(y + (size_t)r * out);
    }
    for (int i = 0; i < n; i++, wp += 4) {
        const float32x4_t w0 = vld1q_f32(wp);
        for (int r = 0; r < rows; r++) s[r] = vmlaq_lane_f32(s[r], w0, vld1_dup_f32(x + (size_t)r * x_stride + i), 0);
    }
    for (int r = 0; r < rows; r++) vst1q_f32(y + (size_t)r * out, s[r]);
}

static inline __attribute__((always_inline)) void gemv_w4(const float *restrict x, const float *restrict wp, int in,
                                                          float *restrict y, const float *restrict init, int init_zero) {
    float32x4_t s0 = init ? vld1q_f32(init) : (init_zero ? vdupq_n_f32(0.0f) : vld1q_f32(y));
    float32x4_t s1 = vdupq_n_f32(0.0f), s2 = s1, s3 = s1;
    int i = 0;
    for (; i + 4 <= in; i += 4, wp += 16) {
        s0 = vmlaq_lane_f32(s0, vld1q_f32(wp + 0), vld1_dup_f32(x + i), 0);
        s1 = vmlaq_lane_f32(s1, vld1q_f32(wp + 4), vld1_dup_f32(x + i + 1), 0);
        s2 = vmlaq_lane_f32(s2, vld1q_f32(wp + 8), vld1_dup_f32(x + i + 2), 0);
        s3 = vmlaq_lane_f32(s3, vld1q_f32(wp + 12), vld1_dup_f32(x + i + 3), 0);
    }
    for (; i < in; i++, wp += 4) s0 = vmlaq_lane_f32(s0, vld1q_f32(wp), vld1_dup_f32(x + i), 0);
    vst1q_f32(y, vaddq_f32(vaddq_f32(s0, s1), vaddq_f32(s2, s3)));
}
#else
MUL_PANEL_DIR(mul_dir_main, serce_vec_t, SERCE_MAIN_WIDE)
GEMV_PANEL(gemv_main, serce_vec_t, SERCE_MAIN_WIDE)
#if SERCE_PACK_W == 16
#define SERCE_W8_WIDE (8 / SERCE_VEC_W)
MUL_PANEL_DIR(mul_dir_w8, serce_vec_t, SERCE_W8_WIDE)
GEMV_PANEL(gemv_w8, serce_vec_t, SERCE_W8_WIDE)
#endif
MUL_PANEL_DIR(mul_dir_w4, v4, 1)
GEMV_PANEL(gemv_w4, v4, 1)
#endif
#undef MUL_PANEL_DIR
#undef GEMV_PANEL

static inline void linear_tail_rem(const float *restrict wt, int n, int rem, const float *restrict x, int x_stride, int rows,
                                   float *restrict y, int out, const float *restrict init, int init_zero) {
    if (rem == 1) {
        int r = 0;
        for (; r < rows; r++) {
            const float *xr = x + (size_t)r * x_stride;
            float acc = init ? init[0] : (init_zero ? 0.0f : y[(size_t)r * out]);
            serce_vec_t sv = {0};
            int i = 0;
            for (; i + SERCE_VEC_W <= n; i += SERCE_VEC_W) sv += *(const serce_vec_t *)(xr + i) * *(const serce_vec_t *)(wt + i);
            acc += hsum_vec(sv);
            for (; i < n; i++) acc += xr[i] * wt[i];
            y[(size_t)r * out] = acc;
        }
        return;
    }
    int r = 0;
    for (; r + 2 <= rows; r += 2) {
        const float *x0 = x + (size_t)r * x_stride, *x1 = x0 + x_stride;
        float *y0 = y + (size_t)r * out, *y1 = y0 + out;
        float a0 = init ? init[0] : (init_zero ? 0.0f : y0[0]);
        float a1 = init ? init[1] : (init_zero ? 0.0f : y0[1]);
        float a2 = rem > 2 ? (init ? init[2] : (init_zero ? 0.0f : y0[2])) : 0.0f;
        float b0 = init ? init[0] : (init_zero ? 0.0f : y1[0]);
        float b1 = init ? init[1] : (init_zero ? 0.0f : y1[1]);
        float b2 = rem > 2 ? (init ? init[2] : (init_zero ? 0.0f : y1[2])) : 0.0f;
        const float *wp = wt;
        for (int i = 0; i < n; i++, wp += rem) {
            const float v0 = x0[i], v1 = x1[i];
            a0 += v0 * wp[0], a1 += v0 * wp[1];
            b0 += v1 * wp[0], b1 += v1 * wp[1];
            if (rem > 2) a2 += v0 * wp[2], b2 += v1 * wp[2];
        }
        y0[0] = a0, y0[1] = a1;
        y1[0] = b0, y1[1] = b1;
        if (rem > 2) y0[2] = a2, y1[2] = b2;
    }
    if (r < rows) {
        const float *xr = x + (size_t)r * x_stride;
        float *yr = y + (size_t)r * out;
        float a0 = init ? init[0] : (init_zero ? 0.0f : yr[0]);
        float a1 = init ? init[1] : (init_zero ? 0.0f : yr[1]);
        float a2 = rem > 2 ? (init ? init[2] : (init_zero ? 0.0f : yr[2])) : 0.0f;
        const float *wp = wt;
        for (int i = 0; i < n; i++, wp += rem) {
            const float v0 = xr[i];
            a0 += v0 * wp[0], a1 += v0 * wp[1];
            if (rem > 2) a2 += v0 * wp[2];
        }
        yr[0] = a0, yr[1] = a1;
        if (rem > 2) yr[2] = a2;
    }
}

/* y = (bias ? bias : (init_zero ? 0 : y)) + x[:, 0:in] * w[w_i0:w_i0+in, :] for panel-packed w.
 * Uses direct row reads with zero packing buffer: row-group-outer keeps x[6 x in] in L1D for L2-resident weights,
 * and panel-outer over M_BLK=48 blocks keeps large (>256 KB) weights hot in L2 across rows. */
static inline void linear_packed_add(const float *restrict w, int w_in, int w_i0, int in, int out, const float *restrict x, int T,
                                     float *restrict y, const float *restrict bias, int init_zero) {
    if (T <= 0 || in <= 0 || out <= 0) return;
    if (T == 1) {
        int o = 0;
        for (; o + SERCE_PACK_W <= out; o += SERCE_PACK_W)
            gemv_main(x, w + ((size_t)o * w_in + (size_t)w_i0 * SERCE_PACK_W), in, y + o, bias ? bias + o : NULL, init_zero);
#if SERCE_PACK_W == 16
        if (o + 8 <= out) {
            gemv_w8(x, w + ((size_t)o * w_in + (size_t)w_i0 * 8), in, y + o, bias ? bias + o : NULL, init_zero);
            o += 8;
        }
#endif
        if (o + 4 <= out) {
            gemv_w4(x, w + ((size_t)o * w_in + (size_t)w_i0 * 4), in, y + o, bias ? bias + o : NULL, init_zero);
            o += 4;
        }
        if (o < out) {
            const int rem = out - o;
            linear_tail_rem(w + (size_t)o * w_in + (size_t)w_i0 * rem, in, rem, x, in, 1, y + o, out, bias ? bias + o : NULL,
                            init_zero);
        }
        return;
    }
#define RUN_ROWS(r_cnt)                                                                                                        \
    do {                                                                                                                       \
        const float *xr = x + (size_t)t * in;                                                                                  \
        float *yr = y + (size_t)t * out;                                                                                       \
        int o = 0;                                                                                                             \
        for (; o + SERCE_PACK_W <= out; o += SERCE_PACK_W)                                                                     \
            mul_dir_main(xr, in, w + (size_t)o * w_in + (size_t)w_i0 * SERCE_PACK_W, in, yr + o, out, r_cnt,                   \
                         bias ? bias + o : NULL, init_zero);                                                                   \
        if (SERCE_PACK_W == 16 && o + 8 <= out) {                                                                              \
            mul_dir_w8_call(xr, in, w + (size_t)o * w_in + (size_t)w_i0 * 8, in, yr + o, out, r_cnt, bias ? bias + o : NULL,   \
                            init_zero);                                                                                        \
            o += 8;                                                                                                            \
        }                                                                                                                      \
        if (o + 4 <= out) {                                                                                                    \
            mul_dir_w4(xr, in, w + (size_t)o * w_in + (size_t)w_i0 * 4, in, yr + o, out, r_cnt, bias ? bias + o : NULL,        \
                       init_zero);                                                                                             \
            o += 4;                                                                                                            \
        }                                                                                                                      \
        if (o < out) {                                                                                                         \
            const int rem = out - o;                                                                                           \
            linear_tail_rem(w + (size_t)o * w_in + (size_t)w_i0 * rem, in, rem, xr, in, r_cnt, yr + o, out,                    \
                            bias ? bias + o : NULL, init_zero);                                                                \
        }                                                                                                                      \
    } while (0)
#if SERCE_PACK_W == 16
#define mul_dir_w8_call mul_dir_w8
#else
#define mul_dir_w8_call mul_dir_w4
#endif
    if ((size_t)in * (size_t)out <= 65536 || T < 12) {
        int t = 0;
        for (; t + 6 <= T; t += 6) RUN_ROWS(6);
        if (t + 4 <= T) {
            RUN_ROWS(4);
            t += 4;
        }
        if (t + 2 <= T) {
            RUN_ROWS(2);
            t += 2;
        }
        if (t < T) RUN_ROWS(1);
#undef RUN_ROWS
    } else {
        enum { M_BLK = 48 };
#define DISPATCH_PANEL(pw, pdir)                                                                                               \
    do {                                                                                                                       \
        const float *wp = w + (size_t)o * w_in + (size_t)w_i0 * (pw);                                                          \
        const float *bi = bias ? bias + o : NULL;                                                                              \
        float *yo = y_base + o;                                                                                                \
        int t = 0;                                                                                                             \
        for (; t + 6 <= rows; t += 6) pdir(x_base + (size_t)t * in, in, wp, in, yo + (size_t)t * out, out, 6, bi, init_zero);  \
        if (t + 4 <= rows) {                                                                                                   \
            pdir(x_base + (size_t)t * in, in, wp, in, yo + (size_t)t * out, out, 4, bi, init_zero);                            \
            t += 4;                                                                                                            \
        }                                                                                                                      \
        if (t + 2 <= rows) {                                                                                                   \
            pdir(x_base + (size_t)t * in, in, wp, in, yo + (size_t)t * out, out, 2, bi, init_zero);                            \
            t += 2;                                                                                                            \
        }                                                                                                                      \
        if (t < rows) pdir(x_base + (size_t)t * in, in, wp, in, yo + (size_t)t * out, out, 1, bi, init_zero);                  \
    } while (0)
        for (int t0 = 0; t0 < T; t0 += M_BLK) {
            const int rows = T - t0 < M_BLK ? T - t0 : M_BLK;
            const float *x_base = x + (size_t)t0 * in;
            float *y_base = y + (size_t)t0 * out;
            int o = 0;
            for (; o + SERCE_PACK_W <= out; o += SERCE_PACK_W) DISPATCH_PANEL(SERCE_PACK_W, mul_dir_main);
#if SERCE_PACK_W == 16
            if (o + 8 <= out) {
                DISPATCH_PANEL(8, mul_dir_w8);
                o += 8;
            }
#endif
            if (o + 4 <= out) {
                DISPATCH_PANEL(4, mul_dir_w4);
                o += 4;
            }
            if (o < out) {
                const int rem = out - o;
                linear_tail_rem(w + (size_t)o * w_in + (size_t)w_i0 * rem, in, rem, x_base, in, rows, y_base + o, out,
                                bias ? bias + o : NULL, init_zero);
            }
        }
#undef DISPATCH_PANEL
    }
#undef mul_dir_w8_call
}

static inline void linear_packed_zero(const float *restrict w, int w_in, int w_i0, int in, int out, const float *restrict x, int T,
                                      float *restrict y) {
    linear_packed_add(w, w_in, w_i0, in, out, x, T, y, NULL, 1);
}

#endif

static inline void linear_add_slice(const linear_t *l, int i0, int n, const float *x, int T, float *y) {
    linear_packed_add(l->w, l->in, i0, n, l->out, x, T, y, NULL, 0);
}

static inline void linear(const linear_t *l, const float *x, int T, float *y) {
    if (l->qtype) {
        serce_linear_q_dispatch(l, x, T, y, l->b, 0);
        return;
    }
    linear_packed_add(l->w, l->in, 0, l->in, l->out, x, T, y, l->b, 0);
}

static inline void layer_norm(const norm_t *n, const float *x, int T, float *y) { /* eps 1e-5; y may be x */
#ifdef SERCE_SCALAR_KERNEL
    const int dim = n->dim;
#if defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
    if (serce_vfp_vec && dim >= 8 && (dim & 7) == 0) {
        serce_norm_vfpvec(x, T, dim, n->g, n->b, y);
        return;
    }
#endif
    const float inv_dim = 1.0f / (float)dim;
    for (int t = 0; t < T; t++) {
        const float *xt = x + (size_t)t * dim;
        float *yt = y + (size_t)t * dim;
        float m0 = 0.0f, m1 = 0.0f, m2 = 0.0f, m3 = 0.0f;
        int c = 0;
        for (; c + 4 <= dim; c += 4) m0 += xt[c], m1 += xt[c + 1], m2 += xt[c + 2], m3 += xt[c + 3];
        for (; c < dim; c++) m0 += xt[c];
        const float mean = ((m0 + m1) + (m2 + m3)) * inv_dim;
        float v0 = 0.0f, v1 = 0.0f, v2 = 0.0f, v3 = 0.0f;
        for (c = 0; c + 4 <= dim; c += 4) {
            const float d0 = xt[c] - mean, d1 = xt[c + 1] - mean, d2 = xt[c + 2] - mean, d3 = xt[c + 3] - mean;
            v0 += d0 * d0, v1 += d1 * d1, v2 += d2 * d2, v3 += d3 * d3;
        }
        for (; c < dim; c++) {
            const float d = xt[c] - mean;
            v0 += d * d;
        }
        const float inv = 1.0f / sqrtf(((v0 + v1) + (v2 + v3)) * inv_dim + 1e-5f);
        for (c = 0; c < dim; c++) yt[c] = (xt[c] - mean) * inv * n->g[c] + n->b[c];
    }
#elif defined(SERCE_ARMV7_NEON)
    const int dim = n->dim;
    const float inv_dim = 1.0f / (float)dim;
    for (int t = 0; t < T; t++) {
        const float *xt = x + (size_t)t * dim;
        float *yt = y + (size_t)t * dim;
        float mean = sum_f32(xt, dim) * inv_dim;
        const float32x4_t vm = vdupq_n_f32(mean);
        float32x4_t vs = vdupq_n_f32(0.0f);
        int c = 0;
        for (; c + 4 <= dim; c += 4) {
            const float32x4_t d = vsubq_f32(vld1q_f32(xt + c), vm);
            vs = vmlaq_f32(vs, d, d);
        }
        const float32x2_t v2 = vadd_f32(vget_low_f32(vs), vget_high_f32(vs));
        float var = vget_lane_f32(vpadd_f32(v2, v2), 0);
        for (; c < dim; c++) {
            const float d = xt[c] - mean;
            var += d * d;
        }
        const float inv = 1.0f / sqrtf(var * inv_dim + 1e-5f);
        const float32x4_t vinv = vdupq_n_f32(inv);
        for (c = 0; c + 4 <= dim; c += 4) {
            const float32x4_t d = vsubq_f32(vld1q_f32(xt + c), vm);
            vst1q_f32(yt + c, vmlaq_f32(vld1q_f32(n->b + c), d, vmulq_f32(vinv, vld1q_f32(n->g + c))));
        }
        for (; c < dim; c++) yt[c] = (xt[c] - mean) * inv * n->g[c] + n->b[c];
    }
#else
    const int dim = n->dim;
    const float inv_dim = 1.0f / (float)dim;
    for (int t = 0; t < T; t++) {
        const float *xt = x + (size_t)t * dim;
        float *yt = y + (size_t)t * dim;
        serce_vec_t ms = {0};
        int c = 0;
        for (; c + SERCE_VEC_W <= dim; c += SERCE_VEC_W) ms += *(const serce_vec_t *)(xt + c);
        float mean = hsum_vec(ms);
        for (; c < dim; c++) mean += xt[c];
        mean *= inv_dim;
        serce_vec_t vm;
        for (int k = 0; k < SERCE_VEC_W; k++) vm[k] = mean;
        serce_vec_t vs = {0};
        for (c = 0; c + SERCE_VEC_W <= dim; c += SERCE_VEC_W) {
            const serce_vec_t d = *(const serce_vec_t *)(xt + c) - vm;
            vs += d * d;
        }
        float var = hsum_vec(vs);
        for (; c < dim; c++) {
            const float d = xt[c] - mean;
            var += d * d;
        }
        const float inv = 1.0f / sqrtf(var * inv_dim + 1e-5f);
        serce_vec_t vinv;
        for (int k = 0; k < SERCE_VEC_W; k++) vinv[k] = inv;
        for (c = 0; c + SERCE_VEC_W <= dim; c += SERCE_VEC_W) {
            const serce_vec_t xv = *(const serce_vec_t *)(xt + c);
            const serce_vec_t gv = *(const serce_vec_t *)(n->g + c);
            const serce_vec_t bv = *(const serce_vec_t *)(n->b + c);
            *(serce_vec_t *)(yt + c) = (xv - vm) * (vinv * gv) + bv;
        }
        for (; c < dim; c++) yt[c] = (xt[c] - mean) * inv * n->g[c] + n->b[c];
    }
#endif
}

static inline float gelu(float x) { return 0.5f * x * (1.0f + erff(x * 0.70710678118654752f)); }
static inline float sigmoid(float x) { return 1.0f / (1.0f + expf(-x)); }
static inline float silu(float x) { return x * sigmoid(x); }

/* e^x within 2e-7, for x <= 88; plain arithmetic, so loops over it vectorize. */
static inline float fast_expf(float x) {
    x = x < -87.0f ? -87.0f : (x > 88.0f ? 88.0f : x);
    const float n = (x * 1.44269504f + 12582912.0f) - 12582912.0f; /* rounds to an integer */
    const float r = (x - n * 0.693359375f) + n * 2.12194440e-4f;
    const float p = 1.0f + r * (1.0f + r * (0.5f + r * (1.6666666e-1f + r * (4.1666666e-2f + r * (8.3333333e-3f + r * 1.3888889e-3f)))));
    const uint32_t bits = (uint32_t)((int32_t)n + 127) << 23;
    float two_n;
    memcpy(&two_n, &bits, sizeof two_n);
    return p * two_n;
}

/* e^x for x <= 0 (softmax): skips the upper clamp. */
static inline float fast_expf_neg(float x) {
    x = x < -87.0f ? -87.0f : x;
    const float n = (x * 1.44269504f + 12582912.0f) - 12582912.0f;
    const float r = (x - n * 0.693359375f) + n * 2.12194440e-4f;
    const float p = 1.0f + r * (1.0f + r * (0.5f + r * (1.6666666e-1f + r * (4.1666666e-2f + r * (8.3333333e-3f + r * 1.3888889e-3f)))));
    const uint32_t bits = (uint32_t)((int32_t)n + 127) << 23;
    float two_n;
    memcpy(&two_n, &bits, sizeof two_n);
    return p * two_n;
}

#ifdef SERCE_SCALAR_KERNEL
/* Tables read with linear interpolation (filled in model.c), several times cheaper than libm on a CPU without vectors. */
#define SIN_STEPS 1024 /* per turn */
#define SIG_STEPS 64   /* per unit */
#define SIG_END 12
#define SP_LO (-8)
#define SP_HI 12
#define SP_STEPS 32
extern float serce_sin_table[SIN_STEPS * 5 / 4 + 1];      /* a quarter more, for the cosine */
extern float serce_exp2_table[256][2];                    /* base, delta for 2^(i/256) */
extern float serce_sigmoid_table[SIG_END * SIG_STEPS + 1];
extern float serce_softplus_table[(SP_HI - SP_LO) * SP_STEPS + 1];

static inline void gelu_all(float *x, size_t n) { /* within 2e-6; branchless ReLU(x) - t2 * Q(t2)^8 */
    size_t i = 0;
#if defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
    if (serce_vfp_vec && n >= 8) {
        serce_gelu_vfpvec(x, n);
        i = n & ~(size_t)7;
    }
#endif
    const float C = 5.199999809e+00f;
    for (; i < n; i++) {
        const float xi = x[i], a = fabsf(xi);
        const float t2 = (a + C) - fabsf(a - C);
        const float relu = 0.5f * (xi + a);
        float q = 1.119504959e-04f + t2 * -5.521781986e-06f;
        q = q * t2 + -1.314688998e-04f;
        q = q * t2 + -7.261062972e-03f;
        q = q * t2 + -4.196080938e-02f;
        q = q * t2 + 8.409001231e-01f;
        q *= q;
        q *= q;
        q *= q;
        x[i] = relu - q * t2;
    }
}

static inline void sin_cos(float x, float *s, float *c) { /* within 5e-6 */
    const float p = x * (float)(SIN_STEPS / (2.0 * M_PI));
    int k = (int)p;
    if (p < 0.0f) k--;
    const float r = p - (float)k, *t = serce_sin_table + (k & (SIN_STEPS - 1));
    *s = t[0] + r * (t[1] - t[0]);
    *c = t[SIN_STEPS / 4] + r * (t[SIN_STEPS / 4 + 1] - t[SIN_STEPS / 4]);
}

static inline float expf_nn(float x) { /* within 1e-6; replaces 6-FMA Horner chain */
    if (x < -87.0f) x = -87.0f;
    if (x > 87.5f) x = 87.5f;
    const float t = x * (1.4426950408889634f * 256.0f);
    int idx = (int)t;
    if (t < 0.0f) idx--;
    const float frac = t - (float)idx;
    const int f = idx & 255;
    const int e = (idx - f) / 256;
    const float *tb = serce_exp2_table[f];
    float mant = tb[0] + frac * tb[1];
    uint32_t bits;
    memcpy(&bits, &mant, sizeof bits);
    bits += (uint32_t)e << 23;
    memcpy(&mant, &bits, sizeof mant);
    return mant;
}

static inline float sigmoid_nn(float x) { /* within 3e-6; zero expf, zero vdiv */
    const float a = fabsf(x);
    float s = 1.0f;
    if (a < SIG_END) {
        const float p = a * SIG_STEPS;
        const int k = (int)p;
        s = serce_sigmoid_table[k] + (p - (float)k) * (serce_sigmoid_table[k + 1] - serce_sigmoid_table[k]);
    }
    return x >= 0.0f ? s : 1.0f - s;
}

static inline float expf_neg_nn(float x) { return expf_nn(x); }
static inline void sin_cos_arr(const float *restrict x, float *restrict sn, float *restrict cs, int n) {
    for (int i = 0; i < n; i++) sin_cos(x[i], &sn[i], &cs[i]);
}
static inline void gelu_fast(float *x, size_t n) { gelu_all(x, n); }

static inline float softplus_nn(float x) { /* within 2e-5; zero log1pf/expf */
    if (x >= (float)SP_HI) return x;
    if (x <= (float)SP_LO) return expf_nn(x);
    const float p = (x - (float)SP_LO) * (float)SP_STEPS;
    const int k = (int)p;
    return serce_softplus_table[k] + (p - (float)k) * (serce_softplus_table[k + 1] - serce_softplus_table[k]);
}
#else
/* Pure-FMA branchless GELU: ReLU(x) - t * Q_deg5(t)^8 (max err 1.88e-6); zero divisions, zero int ops, vectorizes cleanly. */
static inline void gelu_fast(float *x, size_t n) {
    const float C = 5.199999809f;
#if defined(SERCE_ARMV7_NEON)
    const float32x4_t vc = vdupq_n_f32(C), vz = vdupq_n_f32(0.0f);
    const float32x4_t c5 = vdupq_n_f32(-1.926894765e-04f), c4 = vdupq_n_f32(1.953326166e-03f);
    const float32x4_t c3 = vdupq_n_f32(-1.146942843e-03f), c2 = vdupq_n_f32(-3.167298064e-02f);
    const float32x4_t c1 = vdupq_n_f32(-9.151717275e-02f), c0 = vdupq_n_f32(9.170081019e-01f);
    size_t i = 0;
    for (; i + 4 <= n; i += 4) {
        const float32x4_t xi = vld1q_f32(x + i);
        const float32x4_t t = vminq_f32(vabsq_f32(xi), vc);
        const float32x4_t relu = vmaxq_f32(xi, vz);
        float32x4_t q = vmlaq_f32(c4, c5, t);
        q = vmlaq_f32(c3, q, t);
        q = vmlaq_f32(c2, q, t);
        q = vmlaq_f32(c1, q, t);
        q = vmlaq_f32(c0, q, t);
        q = vmulq_f32(q, q);
        q = vmulq_f32(q, q);
        q = vmulq_f32(q, q);
        vst1q_f32(x + i, vmlsq_f32(relu, q, t));
    }
    for (; i < n; i++) {
        const float xi = x[i], a = fabsf(xi);
        const float t = a < C ? a : C;
        const float relu = xi > 0.0f ? xi : 0.0f;
        float q = -1.926894765e-04f * t + 1.953326166e-03f;
        q = q * t + -1.146942843e-03f;
        q = q * t + -3.167298064e-02f;
        q = q * t + -9.151717275e-02f;
        q = q * t + 9.170081019e-01f;
        q *= q;
        q *= q;
        q *= q;
        x[i] = relu - q * t;
    }
#else
    for (size_t i = 0; i < n; i++) {
        const float xi = x[i], a = fabsf(xi);
        const float t = a < C ? a : C;
        const float relu = xi > 0.0f ? xi : 0.0f;
        float q = -1.926894765e-04f * t + 1.953326166e-03f;
        q = q * t + -1.146942843e-03f;
        q = q * t + -3.167298064e-02f;
        q = q * t + -9.151717275e-02f;
        q = q * t + 9.170081019e-01f;
        q *= q;
        q *= q;
        q *= q;
        x[i] = relu - q * t;
    }
#endif
}

static inline void gelu_all(float *x, size_t n) { gelu_fast(x, n); }

/* Cody-Waite range reduction + degree-7/6 minimax sin/cos on [-pi/4, pi/4] (max err 8.3e-8 on [-200, 200]). */
static inline void sin_cos(float x, float *s, float *c) {
    const float kf = (x * 0.63661977236758134f + 12582912.0f) - 12582912.0f;
    const uint32_t q = (uint32_t)(int32_t)kf;
    const float r = ((x - kf * 1.5703125f) - kf * 4.837512969970703e-4f) - kf * 7.549789948768648e-8f;
    const float r2 = r * r;
    const float sp = r + r * r2 * (-1.6666654611e-1f + r2 * (8.3321608736e-3f + r2 * -1.9515295891e-4f));
    const float cp = 1.0f + r2 * (-0.5f + r2 * (4.166664568298827e-2f + r2 * (-1.388731625493765e-3f + r2 * 2.443315711809948e-5f)));
    const float sn0 = (q & 1u) ? cp : sp;
    const float cs0 = (q & 1u) ? sp : cp;
    *s = (q & 2u) ? -sn0 : sn0;
    *c = ((q + 1u) & 2u) ? -cs0 : cs0;
}

static inline float expf_nn(float x) { return fast_expf(x); }
static inline float expf_neg_nn(float x) { return fast_expf_neg(x); }
static inline float sigmoid_nn(float x) { return 1.0f / (1.0f + fast_expf(-x)); }
static inline float softplus_nn(float x) { return x > 20.0f ? x : log1pf(fast_expf(x)); }

static inline void sin_cos_arr(const float *restrict x, float *restrict sn, float *restrict cs, int n) {
    for (int i = 0; i < n; i++) sin_cos(x[i], &sn[i], &cs[i]);
}
#endif

static inline void add(float *x, const float *y, size_t n) {
    size_t i = 0;
#if defined(SERCE_SCALAR_KERNEL) && defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
    if (serce_vfp_vec && n >= 8) {
        serce_add_vfpvec(x, y, n);
        i = n & ~(size_t)7;
    }
#elif defined(SERCE_ARMV7_NEON)
    for (; i + 4 <= n; i += 4) vst1q_f32(x + i, vaddq_f32(vld1q_f32(x + i), vld1q_f32(y + i)));
#endif
    for (; i < n; i++) x[i] += y[i];
}

/* y[f, c] = x[f, c] + g[c] * d[f, c]; y may alias x. */
static inline void add_gated_rows(float *y, const float *x, const float *d, const float *g, int F, int ch) {
#if defined(SERCE_SCALAR_KERNEL) && defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
    if (serce_vfp_vec && ch >= 8) {
        serce_add_gated_vfpvec(y, x, d, g, F, ch);
        const int c0 = ch & ~7;
        if (c0 < ch)
            for (int f = 0; f < F; f++)
                for (int c = c0; c < ch; c++)
                    y[(size_t)f * ch + c] = x[(size_t)f * ch + c] + g[c] * d[(size_t)f * ch + c];
        return;
    }
#elif defined(SERCE_ARMV7_NEON)
    for (int f = 0; f < F; f++) {
        float *yf = y + (size_t)f * ch;
        const float *xf = x + (size_t)f * ch, *df = d + (size_t)f * ch;
        int c = 0;
        for (; c + 4 <= ch; c += 4) vst1q_f32(yf + c, vmlaq_f32(vld1q_f32(xf + c), vld1q_f32(df + c), vld1q_f32(g + c)));
        for (; c < ch; c++) yf[c] = xf[c] + g[c] * df[c];
    }
    return;
#endif
    for (int f = 0; f < F; f++)
        for (int c = 0; c < ch; c++) y[(size_t)f * ch + c] = x[(size_t)f * ch + c] + g[c] * d[(size_t)f * ch + c];
}

/* Depthwise conv over zero-padded input: y[t] = b + sum_j w[j] x[t + j * dilation - pad]. y != x */
static inline void dwconv_dil(const dwconv_t *c, const float *x, int T, int pad, int dilation, float *y) {
#ifdef SERCE_SCALAR_KERNEL
    const int K = c->k, C = c->ch, hi = T - (K - 1) * dilation + pad;
    for (int t = 0; t < T; t++) {
        float *yt = y + (size_t)t * C;
        if (t >= pad && t < hi) {
            int ch = 0;
#if defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
            if (serce_vfp_vec && C >= 8) {
                serce_dwconv_row_vfpvec(c->b, c->w, x + (size_t)(t - pad) * C, K, C, dilation * C * (int)sizeof(float), yt);
                ch = C & ~7;
            }
#endif
            for (; ch + 4 <= C; ch += 4) {
                float a0 = c->b[ch], a1 = c->b[ch + 1], a2 = c->b[ch + 2], a3 = c->b[ch + 3];
                const float *wp = c->w + ch;
                const float *xp = x + (size_t)(t - pad) * C + ch;
                for (int j = 0; j < K; j++, wp += C, xp += (size_t)dilation * C) {
                    a0 += wp[0] * xp[0], a1 += wp[1] * xp[1], a2 += wp[2] * xp[2], a3 += wp[3] * xp[3];
                }
                yt[ch] = a0, yt[ch + 1] = a1, yt[ch + 2] = a2, yt[ch + 3] = a3;
            }
            for (; ch < C; ch++) {
                float a = c->b[ch];
                for (int j = 0; j < K; j++) a += c->w[(size_t)j * C + ch] * x[(size_t)(t + j * dilation - pad) * C + ch];
                yt[ch] = a;
            }
        } else {
            memcpy(yt, c->b, sizeof(float) * C);
            for (int j = 0; j < K; j++) {
                const int s = t + j * dilation - pad;
                if (s < 0 || s >= T) continue;
                const float *w = c->w + (size_t)j * C, *xs = x + (size_t)s * C;
                for (int ch = 0; ch < C; ch++) yt[ch] += w[ch] * xs[ch];
            }
        }
    }
#elif defined(SERCE_ARMV7_NEON)
    const int K = c->k, C = c->ch, hi = T - (K - 1) * dilation + pad;
    const size_t x_step = (size_t)dilation * C;
    for (int t = 0; t < T; t++) {
        float *yt = y + (size_t)t * C;
        if (t >= pad && t < hi) {
            const float *xp0 = x + (size_t)(t - pad) * C;
            int ch = 0;
            for (; ch + 8 <= C; ch += 8) {
                float32x4_t a0 = vld1q_f32(c->b + ch), a1 = vld1q_f32(c->b + ch + 4);
                const float *wp = c->w + ch, *xp = xp0 + ch;
                for (int j = 0; j < K; j++, wp += C, xp += x_step) {
                    a0 = vmlaq_f32(a0, vld1q_f32(wp), vld1q_f32(xp));
                    a1 = vmlaq_f32(a1, vld1q_f32(wp + 4), vld1q_f32(xp + 4));
                }
                vst1q_f32(yt + ch, a0);
                vst1q_f32(yt + ch + 4, a1);
            }
            for (; ch + 4 <= C; ch += 4) {
                float32x4_t a0 = vld1q_f32(c->b + ch);
                const float *wp = c->w + ch, *xp = xp0 + ch;
                for (int j = 0; j < K; j++, wp += C, xp += x_step) a0 = vmlaq_f32(a0, vld1q_f32(wp), vld1q_f32(xp));
                vst1q_f32(yt + ch, a0);
            }
            for (; ch < C; ch++) {
                float a = c->b[ch];
                for (int j = 0; j < K; j++) a += c->w[(size_t)j * C + ch] * xp0[(size_t)j * x_step + ch];
                yt[ch] = a;
            }
        } else {
            memcpy(yt, c->b, sizeof(float) * C);
            for (int j = 0; j < K; j++) {
                const int s = t + j * dilation - pad;
                if (s < 0 || s >= T) continue;
                const float *w = c->w + (size_t)j * C, *xs = x + (size_t)s * C;
                for (int ch = 0; ch < C; ch++) yt[ch] += w[ch] * xs[ch];
            }
        }
    }
#else
    const int K = c->k, C = c->ch, hi = T - (K - 1) * dilation + pad;
    const size_t x_step = (size_t)dilation * C;
    for (int t = 0; t < T; t++) {
        float *yt = y + (size_t)t * C;
        if (t >= pad && t < hi) {
            const float *xp0 = x + (size_t)(t - pad) * C;
            int ch = 0;
            for (; ch + 2 * SERCE_VEC_W <= C; ch += 2 * SERCE_VEC_W) {
                serce_vec_t a0 = *(const serce_vec_t *)(c->b + ch);
                serce_vec_t a1 = *(const serce_vec_t *)(c->b + ch + SERCE_VEC_W);
                const float *wp = c->w + ch, *xp = xp0 + ch;
                for (int j = 0; j < K; j++, wp += C, xp += x_step) {
                    a0 += *(const serce_vec_t *)wp * *(const serce_vec_t *)xp;
                    a1 += *(const serce_vec_t *)(wp + SERCE_VEC_W) * *(const serce_vec_t *)(xp + SERCE_VEC_W);
                }
                *(serce_vec_t *)(yt + ch) = a0;
                *(serce_vec_t *)(yt + ch + SERCE_VEC_W) = a1;
            }
            for (; ch + SERCE_VEC_W <= C; ch += SERCE_VEC_W) {
                serce_vec_t a0 = *(const serce_vec_t *)(c->b + ch);
                const float *wp = c->w + ch, *xp = xp0 + ch;
                for (int j = 0; j < K; j++, wp += C, xp += x_step) a0 += *(const serce_vec_t *)wp * *(const serce_vec_t *)xp;
                *(serce_vec_t *)(yt + ch) = a0;
            }
            for (; ch < C; ch++) {
                float a = c->b[ch];
                for (int j = 0; j < K; j++) a += c->w[(size_t)j * C + ch] * xp0[(size_t)j * x_step + ch];
                yt[ch] = a;
            }
        } else {
            memcpy(yt, c->b, sizeof(float) * C);
            for (int j = 0; j < K; j++) {
                const int s = t + j * dilation - pad;
                if (s < 0 || s >= T) continue;
                const float *w = c->w + (size_t)j * C, *xs = x + (size_t)s * C;
                for (int ch = 0; ch < C; ch++) yt[ch] += w[ch] * xs[ch];
            }
        }
    }
#endif
}

/* pad k/2 is "same", k-1 causal */
static inline void dwconv_pad(const dwconv_t *c, const float *x, int T, int pad, float *y) { dwconv_dil(c, x, T, pad, 1, y); }

static inline void dwconv(const dwconv_t *c, const float *x, int T, float *y) { dwconv_pad(c, x, T, c->k / 2, y); }

static inline void conv1d(const conv_t *c, const float *x, int T, float *y) { /* zero-padded "same"; y != x */
    const int pad = c->k / 2;
    for (int t = 0; t < T; t++) memcpy(y + (size_t)t * c->out, c->b, sizeof(float) * c->out);
    for (int j = 0; j < c->k; j++) { /* tap j reads x[t + j - pad], so the rows t0 .. t1 - 1 */
        const int t0 = j < pad ? pad - j : 0, t1 = j > pad ? T - (j - pad) : T;
        if (t1 > t0) {
            linear_packed_add(c->w + (size_t)j * c->in * c->out, c->in, 0, c->in, c->out,
                              x + (size_t)(t0 + j - pad) * c->in, t1 - t0, y + (size_t)t0 * c->out, NULL, 0);
        }
    }
}

/* LayerNorm without affine, then * (1 + scale) + shift (AdaLN); eps 1e-5; y may be x. */
static inline void adaln_norm(const float *x, int T, int dim, const float *shift, const float *scale, float *y) {
#ifdef SERCE_SCALAR_KERNEL
#if defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
    if (serce_vfp_vec && dim >= 8 && (dim & 7) == 0 && dim <= 256) {
        float g_eff[256];
        for (int c = 0; c < dim; c++) g_eff[c] = 1.0f + scale[c];
        serce_norm_vfpvec(x, T, dim, g_eff, shift, y);
        return;
    }
#endif
    const float inv_dim = 1.0f / (float)dim;
    for (int t = 0; t < T; t++) {
        const float *xt = x + (size_t)t * dim;
        float *yt = y + (size_t)t * dim;
        float m0 = 0.0f, m1 = 0.0f, m2 = 0.0f, m3 = 0.0f;
        int c = 0;
        for (; c + 4 <= dim; c += 4) m0 += xt[c], m1 += xt[c + 1], m2 += xt[c + 2], m3 += xt[c + 3];
        for (; c < dim; c++) m0 += xt[c];
        const float mean = ((m0 + m1) + (m2 + m3)) * inv_dim;
        float v0 = 0.0f, v1 = 0.0f, v2 = 0.0f, v3 = 0.0f;
        for (c = 0; c + 4 <= dim; c += 4) {
            const float d0 = xt[c] - mean, d1 = xt[c + 1] - mean, d2 = xt[c + 2] - mean, d3 = xt[c + 3] - mean;
            v0 += d0 * d0, v1 += d1 * d1, v2 += d2 * d2, v3 += d3 * d3;
        }
        for (; c < dim; c++) {
            const float d = xt[c] - mean;
            v0 += d * d;
        }
        const float inv = 1.0f / sqrtf(((v0 + v1) + (v2 + v3)) * inv_dim + 1e-5f);
        for (c = 0; c < dim; c++) yt[c] = (xt[c] - mean) * inv * (1.0f + scale[c]) + shift[c];
    }
#elif defined(SERCE_ARMV7_NEON)
    float g_buf[256];
    const float *g_eff = NULL;
    if (dim <= 256) {
        for (int c = 0; c < dim; c++) g_buf[c] = 1.0f + scale[c];
        g_eff = g_buf;
    }
    const float inv_dim = 1.0f / (float)dim;
    for (int t = 0; t < T; t++) {
        const float *xt = x + (size_t)t * dim;
        float *yt = y + (size_t)t * dim;
        float mean = sum_f32(xt, dim) * inv_dim;
        const float32x4_t vm = vdupq_n_f32(mean);
        float32x4_t vs = vdupq_n_f32(0.0f);
        int c = 0;
        for (; c + 4 <= dim; c += 4) {
            const float32x4_t d = vsubq_f32(vld1q_f32(xt + c), vm);
            vs = vmlaq_f32(vs, d, d);
        }
        const float32x2_t v2 = vadd_f32(vget_low_f32(vs), vget_high_f32(vs));
        float var = vget_lane_f32(vpadd_f32(v2, v2), 0);
        for (; c < dim; c++) {
            const float d = xt[c] - mean;
            var += d * d;
        }
        const float inv = 1.0f / sqrtf(var * inv_dim + 1e-5f);
        if (g_eff) {
            const float32x4_t vinv = vdupq_n_f32(inv);
            for (c = 0; c + 4 <= dim; c += 4) {
                const float32x4_t d = vsubq_f32(vld1q_f32(xt + c), vm);
                vst1q_f32(yt + c, vmlaq_f32(vld1q_f32(shift + c), d, vmulq_f32(vinv, vld1q_f32(g_eff + c))));
            }
            for (; c < dim; c++) yt[c] = (xt[c] - mean) * inv * g_eff[c] + shift[c];
        } else {
            for (c = 0; c < dim; c++) yt[c] = (xt[c] - mean) * inv * (1.0f + scale[c]) + shift[c];
        }
    }
#else
    float g_buf[256];
    const float *g_eff = NULL;
    if (dim <= 256) {
        for (int c = 0; c < dim; c++) g_buf[c] = 1.0f + scale[c];
        g_eff = g_buf;
    }
    const float inv_dim = 1.0f / (float)dim;
    for (int t = 0; t < T; t++) {
        const float *xt = x + (size_t)t * dim;
        float *yt = y + (size_t)t * dim;
        serce_vec_t ms = {0};
        int c = 0;
        for (; c + SERCE_VEC_W <= dim; c += SERCE_VEC_W) ms += *(const serce_vec_t *)(xt + c);
        float mean = hsum_vec(ms);
        for (; c < dim; c++) mean += xt[c];
        mean *= inv_dim;
        serce_vec_t vm;
        for (int k = 0; k < SERCE_VEC_W; k++) vm[k] = mean;
        serce_vec_t vs = {0};
        for (c = 0; c + SERCE_VEC_W <= dim; c += SERCE_VEC_W) {
            const serce_vec_t d = *(const serce_vec_t *)(xt + c) - vm;
            vs += d * d;
        }
        float var = hsum_vec(vs);
        for (; c < dim; c++) {
            const float d = xt[c] - mean;
            var += d * d;
        }
        const float inv = 1.0f / sqrtf(var * inv_dim + 1e-5f);
        serce_vec_t vinv;
        for (int k = 0; k < SERCE_VEC_W; k++) vinv[k] = inv;
        if (g_eff) {
            for (c = 0; c + SERCE_VEC_W <= dim; c += SERCE_VEC_W) {
                const serce_vec_t xv = *(const serce_vec_t *)(xt + c);
                const serce_vec_t gv = *(const serce_vec_t *)(g_eff + c);
                const serce_vec_t bv = *(const serce_vec_t *)(shift + c);
                *(serce_vec_t *)(yt + c) = (xv - vm) * (vinv * gv) + bv;
            }
            for (; c < dim; c++) yt[c] = (xt[c] - mean) * inv * g_eff[c] + shift[c];
        } else {
            for (c = 0; c < dim; c++) yt[c] = (xt[c] - mean) * inv * (1.0f + scale[c]) + shift[c];
        }
    }
#endif
}

/* Value k of n when x (m values) is stretched linearly over them, ends aligned. */
static inline float lerp_at(const float *x, int m, int k, int n) {
    const float pos = (float)(m - 1) / (float)(n - 1) * (float)k;
    int i = (int)pos;
    if (i > m - 1) i = m - 1;
    const float lam = pos - (float)i;
    return x[i] * (1.0f - lam) + x[i < m - 1 ? i + 1 : i] * lam;
}

static inline uint32_t rand24(uint64_t *state) { /* splitmix64 -> top 24 bits */
    uint64_t z = (*state += 0x9E3779B97F4A7C15ull);
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ull;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBull;
    z ^= z >> 31;
    return (uint32_t)(z >> 40);
}

static inline float rand01(uint64_t *state) { /* splitmix64 -> [0, 1) */
    return (float)rand24(state) * (1.0f / 16777216.0f);
}

static inline float gauss(uint64_t *rng) { /* Box-Muller */
    const float u1 = 1.0f - rand01(rng), u2 = rand01(rng); /* u1 in (0, 1] */
    return sqrtf(-2.0f * logf(u1)) * cosf((float)(2.0 * M_PI) * u2);
}

/* Rotary position embedding on both q and k parts of a fused (T, 3*dim) qkv row, using a double trig recurrence. */
static inline void rope_qk(float *qkv, int T, int stride, int dim, int heads) {
    const int hd = dim / heads, half = hd / 2;
    double dcs[32], dsn[32], cs[32], sn[32];
    const float step = (float)(-log(10000.0) / half);
    for (int i = 0; i < half; i++) {
        const double w = (double)expf((float)i * step);
        dcs[i] = cos(w), dsn[i] = sin(w), cs[i] = 1.0, sn[i] = 0.0;
    }
    for (int t = 0; t < T; t++) {
        float *row = qkv + (size_t)t * stride;
        for (int i = 0; i < half; i++) {
            const float c = (float)cs[i], s = (float)sn[i];
            for (int h = 0; h < heads; h++) {
                float *q = row + h * hd;
                const float q1 = q[i], q2 = q[i + half];
                q[i] = q1 * c - q2 * s;
                q[i + half] = q1 * s + q2 * c;
                float *k = q + dim;
                const float k1 = k[i], k2 = k[i + half];
                k[i] = k1 * c - k2 * s;
                k[i + half] = k1 * s + k2 * c;
            }
            const double nc = cs[i] * dcs[i] - sn[i] * dsn[i], ns = sn[i] * dcs[i] + cs[i] * dsn[i];
            cs[i] = nc, sn[i] = ns;
        }
    }
}

static inline void pack_kt_panel(const float *kh, int stride, int hd, int T, float *dst) {
    int j0 = 0;
#if SERCE_PACK_W == 16
    for (; j0 + 16 <= T; j0 += 16)
        for (int d = 0; d < hd; d++, dst += 16)
            for (int r = 0; r < 16; r++) dst[r] = kh[(size_t)(j0 + r) * stride + d];
#endif
#if SERCE_PACK_W >= 8
    for (; j0 + 8 <= T; j0 += 8)
        for (int d = 0; d < hd; d++, dst += 8)
            for (int r = 0; r < 8; r++) dst[r] = kh[(size_t)(j0 + r) * stride + d];
#endif
    for (; j0 + 4 <= T; j0 += 4)
        for (int d = 0; d < hd; d++, dst += 4)
            for (int r = 0; r < 4; r++) dst[r] = kh[(size_t)(j0 + r) * stride + d];
    const int rem = T - j0;
    if (rem > 0)
        for (int d = 0; d < hd; d++, dst += rem)
            for (int r = 0; r < rem; r++) dst[r] = kh[(size_t)(j0 + r) * stride + d];
}

static inline void pack_v_panel(const float *vh, int stride, int T, int hd, float *dst) {
    int d0 = 0;
#if SERCE_PACK_W == 16
    for (; d0 + 16 <= hd; d0 += 16)
        for (int j = 0; j < T; j++, dst += 16) memcpy(dst, vh + (size_t)j * stride + d0, 16 * sizeof(float));
#endif
#if SERCE_PACK_W >= 8
    for (; d0 + 8 <= hd; d0 += 8)
        for (int j = 0; j < T; j++, dst += 8) memcpy(dst, vh + (size_t)j * stride + d0, 8 * sizeof(float));
#endif
    for (; d0 + 4 <= hd; d0 += 4)
        for (int j = 0; j < T; j++, dst += 4) memcpy(dst, vh + (size_t)j * stride + d0, 4 * sizeof(float));
    const int rem = hd - d0;
    if (rem > 0)
        for (int j = 0; j < T; j++, dst += rem) memcpy(dst, vh + (size_t)j * stride + d0, (size_t)rem * sizeof(float));
}

/* Multi-head attention over a fused (T, 3*dim) qkv: query i attends to keys i - back .. i + fwd (a negative bound is
 * unlimited). scores: T floats. */
static inline void attention(const float *qkv, int T, int dim, int heads, int back, int fwd, float *out, float *scores) {
    const int hd = dim / heads, stride = 3 * dim;
    const float scale = 1.0f / sqrtf((float)hd);
    if (back < 0 && fwd < 0 && T >= 4) {
        const size_t qkv_sz = (size_t)T * hd, s_sz = (size_t)T * T;
        float *buf = malloc(sizeof(float) * (4 * qkv_sz + s_sz));
        if (buf) {
            float *Qh = buf, *Kp = Qh + qkv_sz, *Vp = Kp + qkv_sz, *Oh = Vp + qkv_sz, *S = Oh + qkv_sz;
            for (int h = 0; h < heads; h++) {
                const float *qh = qkv + h * hd, *kh = qh + dim, *vh = kh + dim;
                for (int i = 0; i < T; i++) memcpy(Qh + (size_t)i * hd, qh + (size_t)i * stride, sizeof(float) * hd);
                pack_kt_panel(kh, stride, hd, T, Kp);
                linear_packed_zero(Kp, hd, 0, hd, T, Qh, T, S);
                for (int i = 0; i < T; i++) {
                    float *sr = S + (size_t)i * T;
                    for (int j = 0; j < T; j++) sr[j] *= scale;
#ifdef SERCE_SCALAR_KERNEL
                    float best = -INFINITY, sum = 0.0f;
                    for (int j = 0; j < T; j++)
                        if (sr[j] > best) best = sr[j];
                    for (int j = 0; j < T; j++) sum += (sr[j] = expf_nn(sr[j] - best));
                    const float inv_sum = 1.0f / sum;
#else
                    const float best = max_f32(sr, T);
                    for (int j = 0; j < T; j++) sr[j] = expf_neg_nn(sr[j] - best);
                    const float inv_sum = 1.0f / sum_f32(sr, T);
#endif
                    for (int j = 0; j < T; j++) sr[j] *= inv_sum;
                }
                pack_v_panel(vh, stride, T, hd, Vp);
                linear_packed_zero(Vp, T, 0, T, hd, S, T, Oh);
                for (int i = 0; i < T; i++) memcpy(out + (size_t)i * dim + h * hd, Oh + (size_t)i * hd, sizeof(float) * hd);
            }
            free(buf);
            return;
        }
    }
    for (int h = 0; h < heads; h++)
        for (int i = 0; i < T; i++) {
            const int lo = back < 0 || i - back < 0 ? 0 : i - back;
            const int hi = fwd < 0 || i + fwd > T - 1 ? T - 1 : i + fwd;
            const float *q = qkv + (size_t)i * stride + h * hd;
#ifdef SERCE_SCALAR_KERNEL
            float best = -INFINITY, sum = 0.0f;
            for (int j = lo; j <= hi; j++) {
                const float *k = qkv + (size_t)j * stride + dim + h * hd;
                float s[4] = {0}; /* four sums, as one would wait for itself at every step */
                int d = 0;
                for (; d + 4 <= hd; d += 4)
                    s[0] += q[d] * k[d], s[1] += q[d + 1] * k[d + 1], s[2] += q[d + 2] * k[d + 2], s[3] += q[d + 3] * k[d + 3];
                for (; d < hd; d++) s[0] += q[d] * k[d];
                scores[j] = (s[0] + s[1] + s[2] + s[3]) * scale;
                if (scores[j] > best) best = scores[j];
            }
            for (int j = lo; j <= hi; j++) sum += (scores[j] = expf_nn(scores[j] - best));
            const float inv_sum = 1.0f / sum;
            float *o = out + (size_t)i * dim + h * hd;
            for (int j = lo; j <= hi; j++) scores[j] *= inv_sum;
#if defined(__arm__) && defined(__ARM_FP) && !defined(__ARM_NEON) && !defined(__thumb__)
            if (serce_vfp_vec && hd >= 4) {
                serce_attn_av_vfpvec(scores + lo, qkv + (size_t)lo * stride + 2 * dim + h * hd,
                                     stride * (int)sizeof(float), hi - lo + 1, hd, o);
                continue;
            }
#endif
            memset(o, 0, sizeof(float) * hd);
            int j = lo;
            for (; j + 1 <= hi; j += 2) {
                const float p0 = scores[j], p1 = scores[j + 1];
                const float *v0 = qkv + (size_t)j * stride + 2 * dim + h * hd;
                const float *v1 = v0 + stride;
                for (int d = 0; d < hd; d++) o[d] += p0 * v0[d] + p1 * v1[d];
            }
            for (; j <= hi; j++) {
                const float p = scores[j], *v = qkv + (size_t)j * stride + 2 * dim + h * hd;
                for (int d = 0; d < hd; d++) o[d] += p * v[d];
            }
#else
            int j = lo;
            for (; j + 3 <= hi; j += 4) {
                const float *k0 = qkv + (size_t)j * stride + dim + h * hd;
                const float *k1 = k0 + stride, *k2 = k1 + stride, *k3 = k2 + stride;
                serce_vec_t s0 = {0}, s1 = {0}, s2 = {0}, s3 = {0};
                int d = 0;
                for (; d + SERCE_VEC_W <= hd; d += SERCE_VEC_W) {
                    const serce_vec_t qv = *(const serce_vec_t *)(q + d);
                    s0 += qv * *(const serce_vec_t *)(k0 + d);
                    s1 += qv * *(const serce_vec_t *)(k1 + d);
                    s2 += qv * *(const serce_vec_t *)(k2 + d);
                    s3 += qv * *(const serce_vec_t *)(k3 + d);
                }
                float r0 = hsum_vec(s0), r1 = hsum_vec(s1), r2 = hsum_vec(s2), r3 = hsum_vec(s3);
                for (; d < hd; d++) {
                    const float qd = q[d];
                    r0 += qd * k0[d], r1 += qd * k1[d], r2 += qd * k2[d], r3 += qd * k3[d];
                }
                scores[j] = r0 * scale, scores[j + 1] = r1 * scale, scores[j + 2] = r2 * scale, scores[j + 3] = r3 * scale;
            }
            for (; j <= hi; j++) {
                const float *k = qkv + (size_t)j * stride + dim + h * hd;
                serce_vec_t s0 = {0};
                int d = 0;
                for (; d + SERCE_VEC_W <= hd; d += SERCE_VEC_W) s0 += *(const serce_vec_t *)(q + d) * *(const serce_vec_t *)(k + d);
                float r0 = hsum_vec(s0);
                for (; d < hd; d++) r0 += q[d] * k[d];
                scores[j] = r0 * scale;
            }
            const int len = hi - lo + 1;
            const float best = max_f32(scores + lo, len);
            for (int m = lo; m <= hi; m++) scores[m] = expf_neg_nn(scores[m] - best);
            const float inv_sum = 1.0f / sum_f32(scores + lo, len);
            for (int m = lo; m <= hi; m++) scores[m] *= inv_sum;
            float *o = out + (size_t)i * dim + h * hd;
            const float *v_base = qkv + (size_t)lo * stride + 2 * dim + h * hd;
            const float *p_base = scores + lo;
            int d = 0;
            for (; d + 4 * SERCE_VEC_W <= hd; d += 4 * SERCE_VEC_W) {
                serce_vec_t a0 = {0}, a1 = {0}, a2 = {0}, a3 = {0};
                const float *vp = v_base + d;
                for (int m = 0; m < len; m++, vp += stride) {
                    const float pm = p_base[m];
                    a0 += pm * *(const serce_vec_t *)vp;
                    a1 += pm * *(const serce_vec_t *)(vp + SERCE_VEC_W);
                    a2 += pm * *(const serce_vec_t *)(vp + 2 * SERCE_VEC_W);
                    a3 += pm * *(const serce_vec_t *)(vp + 3 * SERCE_VEC_W);
                }
                *(serce_vec_t *)(o + d) = a0;
                *(serce_vec_t *)(o + d + SERCE_VEC_W) = a1;
                *(serce_vec_t *)(o + d + 2 * SERCE_VEC_W) = a2;
                *(serce_vec_t *)(o + d + 3 * SERCE_VEC_W) = a3;
            }
            for (; d + 3 * SERCE_VEC_W <= hd; d += 3 * SERCE_VEC_W) {
                serce_vec_t a0 = {0}, a1 = {0}, a2 = {0};
                const float *vp = v_base + d;
                for (int m = 0; m < len; m++, vp += stride) {
                    const float pm = p_base[m];
                    a0 += pm * *(const serce_vec_t *)vp;
                    a1 += pm * *(const serce_vec_t *)(vp + SERCE_VEC_W);
                    a2 += pm * *(const serce_vec_t *)(vp + 2 * SERCE_VEC_W);
                }
                *(serce_vec_t *)(o + d) = a0;
                *(serce_vec_t *)(o + d + SERCE_VEC_W) = a1;
                *(serce_vec_t *)(o + d + 2 * SERCE_VEC_W) = a2;
            }
            for (; d + 2 * SERCE_VEC_W <= hd; d += 2 * SERCE_VEC_W) {
                serce_vec_t a0 = {0}, a1 = {0};
                const float *vp = v_base + d;
                for (int m = 0; m < len; m++, vp += stride) {
                    const float pm = p_base[m];
                    a0 += pm * *(const serce_vec_t *)vp;
                    a1 += pm * *(const serce_vec_t *)(vp + SERCE_VEC_W);
                }
                *(serce_vec_t *)(o + d) = a0;
                *(serce_vec_t *)(o + d + SERCE_VEC_W) = a1;
            }
            for (; d + SERCE_VEC_W <= hd; d += SERCE_VEC_W) {
                serce_vec_t a0 = {0};
                const float *vp = v_base + d;
                for (int m = 0; m < len; m++, vp += stride) a0 += p_base[m] * *(const serce_vec_t *)vp;
                *(serce_vec_t *)(o + d) = a0;
            }
            for (; d + 4 <= hd; d += 4) {
                v4 a0 = {0};
                const float *vp = v_base + d;
                for (int m = 0; m < len; m++, vp += stride) a0 += p_base[m] * *(const v4 *)vp;
                *(v4 *)(o + d) = a0;
            }
            for (; d < hd; d++) {
                float a0 = 0.0f;
                const float *vp = v_base + d;
                for (int m = 0; m < len; m++, vp += stride) a0 += p_base[m] * *vp;
                o[d] = a0;
            }
#endif
        }
}

/* ---------------------------------------------------------------- network pieces */

typedef struct { float *h, *qkv, *att, *big, *tmp, *scores; } scratch_t;

/* main.py's ConformerLiteBlock (no padding mask: every frame is real): attention, GLU depthwise conv, FFN. */
static inline void enc_block(const enc_block_t *b, float *x, int T, int heads, scratch_t *s) {
    const int D = b->norm1.dim, H = b->ffn1.out;
    const size_t n = (size_t)T * D;
    layer_norm(&b->norm1, x, T, s->h);
    linear(&b->qkv, s->h, T, s->qkv);
    rope_qk(s->qkv, T, 3 * D, D, heads);
    attention(s->qkv, T, D, heads, -1, -1, s->att, s->scores);
    linear(&b->proj, s->att, T, s->tmp);
    add(x, s->tmp, n);

    layer_norm(&b->norm_c, x, T, s->h);
    linear(&b->pw1, s->h, T, s->big); /* GLU: u * sigmoid(g) */
    for (int t = 0; t < T; t++)
        for (int c = 0; c < D; c++) s->h[t * D + c] = s->big[t * 2 * D + c] * sigmoid_nn(s->big[t * 2 * D + D + c]);
    dwconv(&b->dw, s->h, T, s->att);
    gelu_all(s->att, n);
    linear(&b->pw2, s->att, T, s->tmp);
    add(x, s->tmp, n);

    layer_norm(&b->norm2, x, T, s->h);
    linear(&b->ffn1, s->h, T, s->big);
    gelu_all(s->big, (size_t)T * H);
    linear(&b->ffn2, s->big, T, s->tmp);
    add(x, s->tmp, n);
}

#endif

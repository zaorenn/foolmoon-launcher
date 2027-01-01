/* Quantized weight decoding (SERCEW02 / --quant), variable-sensitivity policy, per-ISA packing and integer GEMM/GEMV
 * kernels. Included from nn.h after loader_t and linear_t are declared. */
#ifndef SERCE_QNN_H
#define SERCE_QNN_H

#if defined(__x86_64__) || defined(_M_X64) || defined(__SSE2__)
#include <immintrin.h>
#endif

#if defined(__aarch64__)
#include <arm_neon.h>
#endif

#define SERCE_DT_FP32 0
#define SERCE_DT_FP16 1
#define SERCE_DT_S8_COL 2
#define SERCE_DT_S6_COL 3

#if defined(SERCE_SCALAR_KERNEL) && defined(__arm__) && !defined(__ARM_NEON) && !defined(__thumb__) && defined(__ARM_ARCH) && \
    (__ARM_ARCH >= 6)
#define SERCE_ARMV6_SMLAD 1
extern void serce_qgemm_3x2_smlad(const uint32_t *xp, const uint32_t *wp, int k2, int32_t *out, int out_stride_bytes,
                                  int groups);
#else
#define SERCE_ARMV6_SMLAD 0
#endif

#if defined(__AVX2__) || defined(__SSE2__) && !defined(__SSSE3__)
#define SERCE_QPW 8
#elif defined(__SSSE3__)
#define SERCE_QPW 4
#elif defined(SERCE_ARMV7_NEON) || defined(__aarch64__)
#define SERCE_QPW 8
#elif SERCE_ARMV6_SMLAD
#define SERCE_QPW 2
#else
#define SERCE_QPW 4
#endif

static inline void serce_free_owned(void **owned, uint32_t n) {
    if (!owned) return;
    for (uint32_t i = 0; i < n; i++) free(owned[i]);
    free(owned);
}

static inline void *serce_owned_alloc(loader_t *L, size_t nbytes) {
    if (L->failed) return NULL;
    if (nbytes == 0) nbytes = 1;
    void *p = calloc(1, nbytes);
    if (!p) {
        snprintf(L->err, L->errlen, "out of memory");
        L->failed = 1;
        return NULL;
    }
    if (L->n_owned == L->cap_owned) {
        const uint32_t nc = L->cap_owned ? L->cap_owned * 2 : 64;
        void **g = realloc(L->owned, sizeof(void *) * nc);
        if (!g) {
            free(p);
            snprintf(L->err, L->errlen, "out of memory");
            L->failed = 1;
            return NULL;
        }
        L->owned = g;
        L->cap_owned = nc;
    }
    L->owned[L->n_owned++] = p;
    return p;
}

static inline float serce_fp16_to_f32(uint16_t h) {
    const uint32_t sign = (uint32_t)(h & 0x8000u) << 16;
    uint32_t exp = (h >> 10) & 0x1fu;
    uint32_t mant = h & 0x03ffu;
    uint32_t bits;
    if (exp == 0) {
        if (mant == 0) {
            bits = sign;
        } else {
            exp = 1;
            while ((mant & 0x0400u) == 0) {
                mant <<= 1;
                exp--;
            }
            mant &= 0x03ffu;
            bits = sign | ((exp + (127 - 15)) << 23) | (mant << 13);
        }
    } else if (exp == 31) {
        bits = sign | 0x7f800000u | (mant << 13);
    } else {
        bits = sign | ((exp + (127 - 15)) << 23) | (mant << 13);
    }
    float out;
    memcpy(&out, &bits, sizeof out);
    return out;
}

static inline void serce_unpack_u6_to_s8(const unsigned char *src, size_t n, int8_t *dst) {
    size_t i = 0, b = 0;
    for (; i + 4 <= n; i += 4, b += 3) {
        const uint32_t w = (uint32_t)src[b] | ((uint32_t)src[b + 1] << 8) | ((uint32_t)src[b + 2] << 16);
        dst[i + 0] = (int8_t)((int)(w & 63u) - 31);
        dst[i + 1] = (int8_t)((int)((w >> 6) & 63u) - 31);
        dst[i + 2] = (int8_t)((int)((w >> 12) & 63u) - 31);
        dst[i + 3] = (int8_t)((int)((w >> 18) & 63u) - 31);
    }
    size_t bit_pos = b * 8;
    for (; i < n; i++, bit_pos += 6) {
        const size_t bi = bit_pos >> 3;
        const unsigned sh = (unsigned)(bit_pos & 7u);
        unsigned v = (unsigned)src[bi] >> sh;
        if (sh > 2) v |= (unsigned)src[bi + 1] << (8u - sh);
        dst[i] = (int8_t)((int)(v & 63u) - 31);
    }
}

/* Variable-sensitivity policy matching scripts/quantize_weights.py.
 * base is the tensor name without ".w". Returns SERCE_DT_FP32 / S8_COL / S6_COL for on-load quantization. */
static inline uint8_t serce_quant_policy(const char *base, int in, int out, int is_fast_tr) {
    if (in < 32 || out <= 8) return SERCE_DT_FP32;
    if (strncmp(base, "dur.", 4) == 0 || strncmp(base, "f0.", 3) == 0 || strncmp(base, "prosody.", 8) == 0 ||
        strncmp(base, "enc.", 4) == 0 || strncmp(base, "spk_", 4) == 0 || strncmp(base, "wh.mel_", 7) == 0 ||
        strcmp(base, "wh.f0_head") == 0 || strcmp(base, "wh.cond") == 0 || strcmp(base, "wh.inp") == 0 ||
        strcmp(base, "wh.out") == 0 || strcmp(base, "mel.inp") == 0 || strcmp(base, "mel.time1") == 0 ||
        strcmp(base, "mel.time2") == 0 || strcmp(base, "mel.spk") == 0 || strcmp(base, "mel.cond1") == 0 ||
        strcmp(base, "mel.cond2") == 0 || strcmp(base, "mel.out") == 0 || strcmp(base, "flow.in") == 0 ||
        strcmp(base, "prosody.in") == 0 || strcmp(base, "voc.inp") == 0 || strcmp(base, "inp") == 0 ||
        strcmp(base, "head") == 0 || strncmp(base, "sub", 3) == 0)
        return SERCE_DT_FP32;
    if (strcmp(base, "voc.out") == 0) return SERCE_DT_S8_COL;
    if (strncmp(base, "dec.", 4) == 0 || strncmp(base, "dec_film.", 9) == 0 || strncmp(base, "mel_to_latent.", 14) == 0 ||
        strcmp(base, "enc_to_dec") == 0)
        return is_fast_tr ? SERCE_DT_S8_COL : SERCE_DT_FP32;
    if (strncmp(base, "mel.", 4) == 0 || strncmp(base, "flow.", 5) == 0) return SERCE_DT_S8_COL;
    if (strncmp(base, "wh.mid.", 7) == 0 || strncmp(base, "wh.enc.", 7) == 0 || strncmp(base, "wh.dec.", 7) == 0 ||
        strncmp(base, "lang.", 5) == 0 || strncmp(base, "voc.", 4) == 0 || strncmp(base, "looped.", 7) == 0 ||
        strncmp(base, "first.", 6) == 0 || strncmp(base, "bridge.", 7) == 0 || strncmp(base, "last.", 5) == 0 ||
        strncmp(base, "tr.", 3) == 0 || strcmp(base, "wh.low") == 0 || strcmp(base, "wh.high") == 0 ||
        strcmp(base, "out") == 0 || strncmp(base, "inter_proj", 10) == 0)
        return SERCE_DT_S6_COL;
    return SERCE_DT_FP32;
}

/* Pack row-major wq (in, out) and per-col sw (out) into the ISA's optimal layout inside L's arena. */
static inline int serce_pack_q_matrix(loader_t *L, const int8_t *wq, const float *sw_in, int in, int out, uint8_t qtype,
                                      linear_t *dst) {
    const int out_pad = (out + SERCE_QPW - 1) & ~(SERCE_QPW - 1);
    float *sw = serce_owned_alloc(L, sizeof(float) * (size_t)out_pad);
    if (!sw) return -1;
    memcpy(sw, sw_in, sizeof(float) * (size_t)out);
    dst->qtype = qtype;
    dst->in = in;
    dst->out = out;
    dst->out_pad = out_pad;
    dst->sw = sw;
    dst->wcs = NULL;

#if defined(__AVX2__)
    const int k4 = (in + 3) / 4;
    int8_t *qw = serce_owned_alloc(L, (size_t)out_pad * (size_t)k4 * 4);
    float *wcs = serce_owned_alloc(L, sizeof(float) * (size_t)out_pad);
    if (!qw || !wcs) return -1;
    for (int o = 0; o < out; o++) {
        int32_t cs = 0;
        for (int i = 0; i < in; i++) cs += wq[(size_t)i * out + o];
        wcs[o] = sw[o] * (float)cs;
    }
    int8_t *p = qw;
    for (int o = 0; o < out_pad; o += 8)
        for (int kg = 0; kg < k4; kg++)
            for (int c = 0; c < 8; c++) {
                const int col = o + c;
                for (int j = 0; j < 4; j++) {
                    const int i = kg * 4 + j;
                    *p++ = (col < out && i < in) ? wq[(size_t)i * out + col] : 0;
                }
            }
    dst->qw = qw;
    dst->wcs = wcs;
#elif defined(__SSSE3__)
    const int k4 = (in + 3) / 4;
    int8_t *qw = serce_owned_alloc(L, (size_t)out_pad * (size_t)k4 * 4);
    float *wcs = serce_owned_alloc(L, sizeof(float) * (size_t)out_pad);
    if (!qw || !wcs) return -1;
    for (int o = 0; o < out; o++) {
        int32_t cs = 0;
        for (int i = 0; i < in; i++) cs += wq[(size_t)i * out + o];
        wcs[o] = sw[o] * (float)cs;
    }
    int8_t *p = qw;
    for (int o = 0; o < out_pad; o += 4)
        for (int kg = 0; kg < k4; kg++)
            for (int c = 0; c < 4; c++) {
                const int col = o + c;
                for (int j = 0; j < 4; j++) {
                    const int i = kg * 4 + j;
                    *p++ = (col < out && i < in) ? wq[(size_t)i * out + col] : 0;
                }
            }
    dst->qw = qw;
    dst->wcs = wcs;
#elif defined(__SSE2__)
    const int k2 = (in + 1) / 2;
    int16_t *qw = serce_owned_alloc(L, sizeof(int16_t) * (size_t)out_pad * (size_t)k2 * 2);
    if (!qw) return -1;
    int16_t *p = qw;
    for (int o = 0; o < out_pad; o += 8)
        for (int kg = 0; kg < k2; kg++)
            for (int half = 0; half < 2; half++)
                for (int c = 0; c < 4; c++) {
                    const int col = o + half * 4 + c;
                    for (int j = 0; j < 2; j++) {
                        const int i = kg * 2 + j;
                        *p++ = (col < out && i < in) ? (int16_t)wq[(size_t)i * out + col] : 0;
                    }
                }
    dst->qw = (const int8_t *)qw;
#elif defined(__aarch64__) && defined(__ARM_FEATURE_DOTPROD)
    const int k4 = (in + 3) / 4;
    int8_t *qw = serce_owned_alloc(L, (size_t)out_pad * (size_t)k4 * 4);
    if (!qw) return -1;
    int8_t *p = qw;
    for (int o = 0; o < out_pad; o += 8)
        for (int kg = 0; kg < k4; kg++)
            for (int c = 0; c < 8; c++) {
                const int col = o + c;
                for (int j = 0; j < 4; j++) {
                    const int i = kg * 4 + j;
                    *p++ = (col < out && i < in) ? wq[(size_t)i * out + col] : 0;
                }
            }
    dst->qw = qw;
#elif defined(__aarch64__) || defined(SERCE_ARMV7_NEON)
    int8_t *qw = serce_owned_alloc(L, (size_t)out_pad * (size_t)in);
    if (!qw) return -1;
    int8_t *p = qw;
    for (int o = 0; o < out_pad; o += 8)
        for (int i = 0; i < in; i++)
            for (int c = 0; c < 8; c++) {
                const int col = o + c;
                *p++ = (col < out) ? wq[(size_t)i * out + col] : 0;
            }
    dst->qw = qw;
#elif SERCE_ARMV6_SMLAD
    const int k2 = (in + 1) / 2;
    int8_t *qw = serce_owned_alloc(L, (size_t)(out_pad / 2) * (size_t)k2 * 4);
    if (!qw) return -1;
    int8_t *p = qw;
    for (int o = 0; o < out_pad; o += 2)
        for (int kg = 0; kg < k2; kg++) {
            const int i0 = kg * 2, i1 = i0 + 1;
            const int c0 = o, c1 = o + 1;
            *p++ = (c0 < out) ? wq[(size_t)i0 * out + c0] : 0;
            *p++ = (c1 < out) ? wq[(size_t)i0 * out + c1] : 0;
            *p++ = (c0 < out && i1 < in) ? wq[(size_t)i1 * out + c0] : 0;
            *p++ = (c1 < out && i1 < in) ? wq[(size_t)i1 * out + c1] : 0;
        }
    dst->qw = qw;
#else
    int8_t *qw = serce_owned_alloc(L, (size_t)out_pad * (size_t)in);
    if (!qw) return -1;
    int8_t *p = qw;
    for (int o = 0; o < out_pad; o += 4)
        for (int i = 0; i < in; i++)
            for (int c = 0; c < 4; c++) {
                const int col = o + c;
                *p++ = (col < out) ? wq[(size_t)i * out + col] : 0;
            }
    dst->qw = qw;
#endif
    return 0;
}

static inline int serce_quantize_and_pack(loader_t *L, const float *w, int in, int out, uint8_t qtype, linear_t *dst) {
    const float qmax = qtype == SERCE_DT_S6_COL ? 31.0f : 127.0f;
    int8_t *wq = malloc((size_t)in * (size_t)out);
    float *sw = malloc(sizeof(float) * (size_t)out);
    if (!wq || !sw) {
        free(wq);
        free(sw);
        snprintf(L->err, L->errlen, "out of memory");
        L->failed = 1;
        return -1;
    }
    for (int o = 0; o < out; o++) {
        float amax = 1e-12f;
        for (int i = 0; i < in; i++) {
            const float v = fabsf(w[(size_t)i * out + o]);
            if (v > amax) amax = v;
        }
        sw[o] = amax / qmax;
        const float inv = qmax / amax;
        for (int i = 0; i < in; i++) {
            int q = (int)lrintf(w[(size_t)i * out + o] * inv);
            if (q > (int)qmax) q = (int)qmax;
            if (q < -(int)qmax) q = -(int)qmax;
            wq[(size_t)i * out + o] = (int8_t)q;
        }
    }
    const int rc = serce_pack_q_matrix(L, wq, sw, in, out, qtype, dst);
    free(wq);
    free(sw);
    return rc;
}

/* ---------------------------------------------------------------- quantized GEMM / GEMV */

#if defined(__AVX2__)
static inline void serce_qx_u7_avx2(const float *restrict x, int T, int in, uint32_t *restrict xq_u32,
                                    float *restrict xmin_arr, float *restrict sx_arr) {
    const int k4 = (in + 3) / 4;
    const __m256 v127 = _mm256_set1_ps(127.0f);
    for (int t = 0; t < T; t++) {
        const float *xr = x + (size_t)t * in;
        uint8_t *dst = (uint8_t *)(xq_u32 + (size_t)t * k4);
        __m256 vmin = _mm256_set1_ps(xr[0]), vmax = vmin;
        int i = 0;
        for (; i + 8 <= in; i += 8) {
            const __m256 v = _mm256_loadu_ps(xr + i);
            vmin = _mm256_min_ps(vmin, v);
            vmax = _mm256_max_ps(vmax, v);
        }
        __m128 lmin = _mm_min_ps(_mm256_castps256_ps128(vmin), _mm256_extractf128_ps(vmin, 1));
        __m128 lmax = _mm_max_ps(_mm256_castps256_ps128(vmax), _mm256_extractf128_ps(vmax, 1));
        lmin = _mm_min_ps(lmin, _mm_movehl_ps(lmin, lmin));
        lmin = _mm_min_ss(lmin, _mm_shuffle_ps(lmin, lmin, 1));
        lmax = _mm_max_ps(lmax, _mm_movehl_ps(lmax, lmax));
        lmax = _mm_max_ss(lmax, _mm_shuffle_ps(lmax, lmax, 1));
        float mn = _mm_cvtss_f32(lmin), mx = _mm_cvtss_f32(lmax);
        for (; i < in; i++) {
            if (xr[i] < mn) mn = xr[i];
            if (xr[i] > mx) mx = xr[i];
        }
        const float range = mx - mn;
        const float sx = range > 1e-12f ? range * (1.0f / 127.0f) : 0.0f;
        const float inv = range > 1e-12f ? 127.0f / range : 0.0f;
        xmin_arr[t] = mn;
        sx_arr[t] = sx;
        const __m256 vmn = _mm256_set1_ps(mn), vinv = _mm256_set1_ps(inv);
        i = 0;
        for (; i + 16 <= in; i += 16) {
            const __m256 f0 = _mm256_min_ps(_mm256_mul_ps(_mm256_sub_ps(_mm256_loadu_ps(xr + i), vmn), vinv), v127);
            const __m256 f1 = _mm256_min_ps(_mm256_mul_ps(_mm256_sub_ps(_mm256_loadu_ps(xr + i + 8), vmn), vinv), v127);
            const __m256i p16 = _mm256_packs_epi32(_mm256_cvtps_epi32(f0), _mm256_cvtps_epi32(f1));
            const __m128i u8_a = _mm_packus_epi16(_mm256_castsi256_si128(p16), _mm256_extracti128_si256(p16, 1));
            _mm_storeu_si128((__m128i *)(dst + i), _mm_shuffle_epi32(u8_a, _MM_SHUFFLE(3, 1, 2, 0)));
        }
        for (; i + 8 <= in; i += 8) {
            const __m256 f0 = _mm256_min_ps(_mm256_mul_ps(_mm256_sub_ps(_mm256_loadu_ps(xr + i), vmn), vinv), v127);
            const __m256i qi = _mm256_cvtps_epi32(f0);
            const __m128i p16 = _mm_packs_epi32(_mm256_castsi256_si128(qi), _mm256_extracti128_si256(qi, 1));
            _mm_storel_epi64((__m128i *)(dst + i), _mm_packus_epi16(p16, p16));
        }
        for (; i < in; i++) {
            const int q = (int)lrintf((xr[i] - mn) * inv);
            dst[i] = (uint8_t)(q < 0 ? 0 : (q > 127 ? 127 : q));
        }
        for (; i < k4 * 4; i++) dst[i] = 0;
    }
}

static inline void serce_store_q8_avx2(float *dst, int cols, __m256 v, int add_to_y) {
    if (cols == 8) {
        if (add_to_y) v = _mm256_add_ps(v, _mm256_loadu_ps(dst));
        _mm256_storeu_ps(dst, v);
    } else {
        float tmp[8];
        _mm256_storeu_ps(tmp, v);
        if (add_to_y)
            for (int c = 0; c < cols; c++) dst[c] += tmp[c];
        else
            memcpy(dst, tmp, sizeof(float) * (size_t)cols);
    }
}

static inline void serce_dequant_q8_fast_avx2(float *yr, int out, int rows, const int32_t acc[][8],
                                              const float *xmin, const float *sx, __m256 sw, __m256 cs, __m256 bv) {
    for (int r = 0; r < rows; r++)
        _mm256_storeu_ps(yr + (size_t)r * out,
                         _mm256_fmadd_ps(_mm256_mul_ps(_mm256_set1_ps(sx[r]), sw),
                                         _mm256_cvtepi32_ps(_mm256_loadu_si256((const __m256i *)acc[r])),
                                         _mm256_fmadd_ps(_mm256_set1_ps(xmin[r]), cs, bv)));
}

static inline void serce_dequant_q8_avx2(float *yr, int out, int rows, int cols, const int32_t acc[][8],
                                         const float *xmin, const float *sx, __m256 sw, __m256 cs, __m256 bv,
                                         int add_no_bias) {
    if (cols == 8 && !add_no_bias) {
        serce_dequant_q8_fast_avx2(yr, out, rows, acc, xmin, sx, sw, cs, bv);
        return;
    }
    for (int r = 0; r < rows; r++) {
        const __m256 v = _mm256_fmadd_ps(_mm256_mul_ps(_mm256_set1_ps(sx[r]), sw),
                                         _mm256_cvtepi32_ps(_mm256_loadu_si256((const __m256i *)acc[r])),
                                         _mm256_fmadd_ps(_mm256_set1_ps(xmin[r]), cs, bv));
        serce_store_q8_avx2(yr + (size_t)r * out, cols, v, add_no_bias);
    }
}

#if defined(__x86_64__)
/* Zero-spill 6x8 W6A7 micro-kernel: ymm0..5=s0..5, ymm6..11=p0..5, ymm12=ones, ymm13=w, ymm14=xv, ymm15=tmp. */
static __attribute__((noinline, unused)) void serce_qgemm_w6_6x8_avx2(const uint32_t *restrict xr, int k4,
                                                                      const int8_t *restrict wp, int32_t out_acc[6][8]) {
    const uint32_t *x0 = xr, *x1 = x0 + k4, *x2 = x1 + k4, *x3 = x2 + k4, *x4 = x3 + k4, *x5 = x4 + k4;
    int k4_groups = k4 >> 2, rem = k4 & 3;
    const int8_t *pw = wp;
    __asm__ volatile(
        "vpxor %%ymm0, %%ymm0, %%ymm0\n\t"
        "vpxor %%ymm1, %%ymm1, %%ymm1\n\t"
        "vpxor %%ymm2, %%ymm2, %%ymm2\n\t"
        "vpxor %%ymm3, %%ymm3, %%ymm3\n\t"
        "vpxor %%ymm4, %%ymm4, %%ymm4\n\t"
        "vpxor %%ymm5, %%ymm5, %%ymm5\n\t"
        "vpcmpeqd %%ymm12, %%ymm12, %%ymm12\n\t"
        "vpsrlw $15, %%ymm12, %%ymm12\n\t"
        "testl %[ng], %[ng]\n\t"
        "jle 2f\n\t"
        ".p2align 4\n"
        "1:\n\t"
        "vmovdqu (%[pw]), %%ymm13\n\t"
        "vpbroadcastd (%[x0]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm6\n\t"
        "vpbroadcastd (%[x1]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm7\n\t"
        "vpbroadcastd (%[x2]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm8\n\t"
        "vpbroadcastd (%[x3]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm9\n\t"
        "vpbroadcastd (%[x4]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm10\n\t"
        "vpbroadcastd (%[x5]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm11\n\t"
        "vmovdqu 32(%[pw]), %%ymm13\n\t"
        "vpbroadcastd 4(%[x0]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm6, %%ymm6\n\t"
        "vpbroadcastd 4(%[x1]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm7, %%ymm7\n\t"
        "vpbroadcastd 4(%[x2]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm8, %%ymm8\n\t"
        "vpbroadcastd 4(%[x3]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm9, %%ymm9\n\t"
        "vpbroadcastd 4(%[x4]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm10, %%ymm10\n\t"
        "vpbroadcastd 4(%[x5]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm11, %%ymm11\n\t"
        "vmovdqu 64(%[pw]), %%ymm13\n\t"
        "vpbroadcastd 8(%[x0]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm6, %%ymm6\n\t"
        "vpbroadcastd 8(%[x1]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm7, %%ymm7\n\t"
        "vpbroadcastd 8(%[x2]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm8, %%ymm8\n\t"
        "vpbroadcastd 8(%[x3]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm9, %%ymm9\n\t"
        "vpbroadcastd 8(%[x4]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm10, %%ymm10\n\t"
        "vpbroadcastd 8(%[x5]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm11, %%ymm11\n\t"
        "vmovdqu 96(%[pw]), %%ymm13\n\t"
        "vpbroadcastd 12(%[x0]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm6, %%ymm6\n\t"
        "vpbroadcastd 12(%[x1]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm7, %%ymm7\n\t"
        "vpbroadcastd 12(%[x2]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm8, %%ymm8\n\t"
        "vpbroadcastd 12(%[x3]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm9, %%ymm9\n\t"
        "vpbroadcastd 12(%[x4]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm10, %%ymm10\n\t"
        "vpbroadcastd 12(%[x5]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm15\n\t" "vpaddw %%ymm15, %%ymm11, %%ymm11\n\t"
        "vpmaddwd %%ymm12, %%ymm6, %%ymm6\n\t"   "vpaddd %%ymm6, %%ymm0, %%ymm0\n\t"
        "vpmaddwd %%ymm12, %%ymm7, %%ymm7\n\t"   "vpaddd %%ymm7, %%ymm1, %%ymm1\n\t"
        "vpmaddwd %%ymm12, %%ymm8, %%ymm8\n\t"   "vpaddd %%ymm8, %%ymm2, %%ymm2\n\t"
        "vpmaddwd %%ymm12, %%ymm9, %%ymm9\n\t"   "vpaddd %%ymm9, %%ymm3, %%ymm3\n\t"
        "vpmaddwd %%ymm12, %%ymm10, %%ymm10\n\t" "vpaddd %%ymm10, %%ymm4, %%ymm4\n\t"
        "vpmaddwd %%ymm12, %%ymm11, %%ymm11\n\t" "vpaddd %%ymm11, %%ymm5, %%ymm5\n\t"
        "addq $128, %[pw]\n\t"
        "addq $16, %[x0]\n\t" "addq $16, %[x1]\n\t" "addq $16, %[x2]\n\t"
        "addq $16, %[x3]\n\t" "addq $16, %[x4]\n\t" "addq $16, %[x5]\n\t"
        "decl %[ng]\n\t"
        "jnz 1b\n"
        "2:\n\t"
        "testl %[rem], %[rem]\n\t"
        "jle 4f\n"
        "3:\n\t"
        "vmovdqu (%[pw]), %%ymm13\n\t"
        "vpbroadcastd (%[x0]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm6\n\t" "vpmaddwd %%ymm12, %%ymm6, %%ymm6\n\t" "vpaddd %%ymm6, %%ymm0, %%ymm0\n\t"
        "vpbroadcastd (%[x1]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm7\n\t" "vpmaddwd %%ymm12, %%ymm7, %%ymm7\n\t" "vpaddd %%ymm7, %%ymm1, %%ymm1\n\t"
        "vpbroadcastd (%[x2]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm8\n\t" "vpmaddwd %%ymm12, %%ymm8, %%ymm8\n\t" "vpaddd %%ymm8, %%ymm2, %%ymm2\n\t"
        "vpbroadcastd (%[x3]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm9\n\t" "vpmaddwd %%ymm12, %%ymm9, %%ymm9\n\t" "vpaddd %%ymm9, %%ymm3, %%ymm3\n\t"
        "vpbroadcastd (%[x4]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm10\n\t" "vpmaddwd %%ymm12, %%ymm10, %%ymm10\n\t" "vpaddd %%ymm10, %%ymm4, %%ymm4\n\t"
        "vpbroadcastd (%[x5]), %%ymm14\n\t" "vpmaddubsw %%ymm13, %%ymm14, %%ymm11\n\t" "vpmaddwd %%ymm12, %%ymm11, %%ymm11\n\t" "vpaddd %%ymm11, %%ymm5, %%ymm5\n\t"
        "addq $32, %[pw]\n\t"
        "addq $4, %[x0]\n\t" "addq $4, %[x1]\n\t" "addq $4, %[x2]\n\t"
        "addq $4, %[x3]\n\t" "addq $4, %[x4]\n\t" "addq $4, %[x5]\n\t"
        "decl %[rem]\n\t"
        "jnz 3b\n"
        "4:\n\t"
        "vmovdqu %%ymm0, 0(%[out])\n\t"
        "vmovdqu %%ymm1, 32(%[out])\n\t"
        "vmovdqu %%ymm2, 64(%[out])\n\t"
        "vmovdqu %%ymm3, 96(%[out])\n\t"
        "vmovdqu %%ymm4, 128(%[out])\n\t"
        "vmovdqu %%ymm5, 160(%[out])\n\t"
        : [pw]"+r"(pw), [x0]"+r"(x0), [x1]"+r"(x1), [x2]"+r"(x2), [x3]"+r"(x3), [x4]"+r"(x4), [x5]"+r"(x5),
          [ng]"+r"(k4_groups), [rem]"+r"(rem)
        : [out]"r"(out_acc)
        : "memory", "cc", "ymm0", "ymm1", "ymm2", "ymm3", "ymm4", "ymm5", "ymm6", "ymm7",
          "ymm8", "ymm9", "ymm10", "ymm11", "ymm12", "ymm13", "ymm14", "ymm15");
}
#endif

static __attribute__((noinline, unused)) void serce_qgemm_w6_4x8_avx2(const uint32_t *restrict xr, int k4,
                                                                      const int8_t *restrict wp, int32_t out_acc[4][8]) {
    const __m256i ones = _mm256_set1_epi16(1);
    __m256i s0 = _mm256_setzero_si256(), s1 = s0, s2 = s0, s3 = s0;
    const uint32_t *x0 = xr, *x1 = x0 + k4, *x2 = x1 + k4, *x3 = x2 + k4;
    int kg = 0;
    for (; kg + 4 <= k4; kg += 4) {
        __m256i p0, p1, p2, p3;
        {
            const __m256i w = _mm256_loadu_si256((const __m256i *)wp); wp += 32;
            p0 = _mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg]), w);
            p1 = _mm256_maddubs_epi16(_mm256_set1_epi32((int)x1[kg]), w);
            p2 = _mm256_maddubs_epi16(_mm256_set1_epi32((int)x2[kg]), w);
            p3 = _mm256_maddubs_epi16(_mm256_set1_epi32((int)x3[kg]), w);
        }
        for (int u = 1; u < 4; u++) {
            __asm__ volatile("" : "+r"(wp), "+x"(p0), "+x"(p1), "+x"(p2), "+x"(p3));
            const __m256i w = _mm256_loadu_si256((const __m256i *)wp); wp += 32;
            p0 = _mm256_add_epi16(p0, _mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg + u]), w));
            p1 = _mm256_add_epi16(p1, _mm256_maddubs_epi16(_mm256_set1_epi32((int)x1[kg + u]), w));
            p2 = _mm256_add_epi16(p2, _mm256_maddubs_epi16(_mm256_set1_epi32((int)x2[kg + u]), w));
            p3 = _mm256_add_epi16(p3, _mm256_maddubs_epi16(_mm256_set1_epi32((int)x3[kg + u]), w));
        }
        s0 = _mm256_add_epi32(s0, _mm256_madd_epi16(p0, ones));
        s1 = _mm256_add_epi32(s1, _mm256_madd_epi16(p1, ones));
        s2 = _mm256_add_epi32(s2, _mm256_madd_epi16(p2, ones));
        s3 = _mm256_add_epi32(s3, _mm256_madd_epi16(p3, ones));
    }
    for (; kg < k4; kg++, wp += 32) {
        const __m256i w = _mm256_loadu_si256((const __m256i *)wp);
        s0 = _mm256_add_epi32(s0, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg]), w), ones));
        s1 = _mm256_add_epi32(s1, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x1[kg]), w), ones));
        s2 = _mm256_add_epi32(s2, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x2[kg]), w), ones));
        s3 = _mm256_add_epi32(s3, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x3[kg]), w), ones));
    }
    _mm256_storeu_si256((__m256i *)out_acc[0], s0);
    _mm256_storeu_si256((__m256i *)out_acc[1], s1);
    _mm256_storeu_si256((__m256i *)out_acc[2], s2);
    _mm256_storeu_si256((__m256i *)out_acc[3], s3);
}

static __attribute__((noinline, unused)) void serce_qgemm_w6_1x8_avx2(const uint32_t *restrict x0, int k4,
                                                                      const int8_t *restrict wp, int32_t out_acc[8]) {
    const __m256i ones = _mm256_set1_epi16(1);
    __m256i s0 = _mm256_setzero_si256();
    int kg = 0;
    for (; kg + 4 <= k4; kg += 4, wp += 128) {
        const __m256i p0 = _mm256_add_epi16(
            _mm256_add_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg + 0]), _mm256_loadu_si256((const __m256i *)(wp + 0))),
                             _mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg + 1]), _mm256_loadu_si256((const __m256i *)(wp + 32)))),
            _mm256_add_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg + 2]), _mm256_loadu_si256((const __m256i *)(wp + 64))),
                             _mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg + 3]), _mm256_loadu_si256((const __m256i *)(wp + 96)))));
        s0 = _mm256_add_epi32(s0, _mm256_madd_epi16(p0, ones));
    }
    for (; kg < k4; kg++, wp += 32)
        s0 = _mm256_add_epi32(s0, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg]), _mm256_loadu_si256((const __m256i *)wp)), ones));
    _mm256_storeu_si256((__m256i *)out_acc, s0);
}

static __attribute__((noinline, unused)) void serce_qgemm_w8_8x8_avx2(const uint32_t *restrict xr, int k4,
                                                                      const int8_t *restrict wp, int32_t out_acc[8][8]) {
    const __m256i ones = _mm256_set1_epi16(1);
    __m256i s0 = _mm256_setzero_si256(), s1 = s0, s2 = s0, s3 = s0, s4 = s0, s5 = s0, s6 = s0, s7 = s0;
    const uint32_t *x0 = xr, *x1 = x0 + k4, *x2 = x1 + k4, *x3 = x2 + k4;
    const uint32_t *x4 = x3 + k4, *x5 = x4 + k4, *x6 = x5 + k4, *x7 = x6 + k4;
    for (int kg = 0; kg < k4; kg++, wp += 32) {
        const __m256i w = _mm256_loadu_si256((const __m256i *)wp);
        s0 = _mm256_add_epi32(s0, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg]), w), ones));
        s1 = _mm256_add_epi32(s1, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x1[kg]), w), ones));
        s2 = _mm256_add_epi32(s2, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x2[kg]), w), ones));
        s3 = _mm256_add_epi32(s3, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x3[kg]), w), ones));
        s4 = _mm256_add_epi32(s4, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x4[kg]), w), ones));
        s5 = _mm256_add_epi32(s5, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x5[kg]), w), ones));
        s6 = _mm256_add_epi32(s6, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x6[kg]), w), ones));
        s7 = _mm256_add_epi32(s7, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x7[kg]), w), ones));
    }
    _mm256_storeu_si256((__m256i *)out_acc[0], s0);
    _mm256_storeu_si256((__m256i *)out_acc[1], s1);
    _mm256_storeu_si256((__m256i *)out_acc[2], s2);
    _mm256_storeu_si256((__m256i *)out_acc[3], s3);
    _mm256_storeu_si256((__m256i *)out_acc[4], s4);
    _mm256_storeu_si256((__m256i *)out_acc[5], s5);
    _mm256_storeu_si256((__m256i *)out_acc[6], s6);
    _mm256_storeu_si256((__m256i *)out_acc[7], s7);
}

static __attribute__((noinline, unused)) void serce_qgemm_w8_4x8_avx2(const uint32_t *restrict xr, int k4,
                                                                      const int8_t *restrict wp, int32_t out_acc[4][8]) {
    const __m256i ones = _mm256_set1_epi16(1);
    __m256i s0 = _mm256_setzero_si256(), s1 = s0, s2 = s0, s3 = s0;
    const uint32_t *x0 = xr, *x1 = x0 + k4, *x2 = x1 + k4, *x3 = x2 + k4;
    for (int kg = 0; kg < k4; kg++, wp += 32) {
        const __m256i w = _mm256_loadu_si256((const __m256i *)wp);
        s0 = _mm256_add_epi32(s0, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg]), w), ones));
        s1 = _mm256_add_epi32(s1, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x1[kg]), w), ones));
        s2 = _mm256_add_epi32(s2, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x2[kg]), w), ones));
        s3 = _mm256_add_epi32(s3, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x3[kg]), w), ones));
    }
    _mm256_storeu_si256((__m256i *)out_acc[0], s0);
    _mm256_storeu_si256((__m256i *)out_acc[1], s1);
    _mm256_storeu_si256((__m256i *)out_acc[2], s2);
    _mm256_storeu_si256((__m256i *)out_acc[3], s3);
}

static __attribute__((noinline, unused)) void serce_qgemm_w8_1x8_avx2(const uint32_t *restrict x0, int k4,
                                                                      const int8_t *restrict wp, int32_t out_acc[8]) {
    const __m256i ones = _mm256_set1_epi16(1);
    __m256i s0 = _mm256_setzero_si256(), s1 = s0;
    int kg = 0;
    for (; kg + 2 <= k4; kg += 2, wp += 64) {
        s0 = _mm256_add_epi32(s0, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg]), _mm256_loadu_si256((const __m256i *)wp)), ones));
        s1 = _mm256_add_epi32(s1, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg + 1]), _mm256_loadu_si256((const __m256i *)(wp + 32))), ones));
    }
    s0 = _mm256_add_epi32(s0, s1);
    for (; kg < k4; kg++, wp += 32)
        s0 = _mm256_add_epi32(s0, _mm256_madd_epi16(_mm256_maddubs_epi16(_mm256_set1_epi32((int)x0[kg]), _mm256_loadu_si256((const __m256i *)wp)), ones));
    _mm256_storeu_si256((__m256i *)out_acc, s0);
}

static inline void serce_linear_q_avx2(const linear_t *l, const float *x, int T, float *y, const float *bias, int add_to_y) {
    const int in = l->in, k4 = (in + 3) / 4, out = l->out, out_pad = l->out_pad;
    const int is_s6 = l->qtype == SERCE_DT_S6_COL;
    const int add_no_bias = add_to_y && !bias;
    const int8_t *wp0 = l->qw;
    const float *sw = l->sw, *wcs = l->wcs;
    float bias_z[8] = {0};

    if (T == 1) {
        uint32_t stack_x[512];
        uint32_t *xq = k4 <= 512 ? stack_x : malloc(sizeof(uint32_t) * (size_t)k4);
        if (!xq) return;
        float mn0, sx0;
        serce_qx_u7_avx2(x, 1, in, xq, &mn0, &sx0);
        const __m256 vmn = _mm256_set1_ps(mn0), vsx = _mm256_set1_ps(sx0);
        const __m256i ones = _mm256_set1_epi16(1);
        int o = 0;
        for (; o + 16 <= out_pad; o += 16) {
            const int8_t *w0 = wp0 + (size_t)o * k4 * 4;
            const int8_t *w1 = w0 + (size_t)8 * k4 * 4;
            __m256i a0 = _mm256_setzero_si256(), a1 = _mm256_setzero_si256();
            int kg = 0;
            if (is_s6) {
                for (; kg + 4 <= k4; kg += 4, w0 += 128, w1 += 128) {
                    const __m256i x0 = _mm256_set1_epi32((int)xq[kg + 0]);
                    const __m256i x1 = _mm256_set1_epi32((int)xq[kg + 1]);
                    const __m256i x2 = _mm256_set1_epi32((int)xq[kg + 2]);
                    const __m256i x3 = _mm256_set1_epi32((int)xq[kg + 3]);
                    const __m256i t0 = _mm256_add_epi16(
                        _mm256_add_epi16(_mm256_maddubs_epi16(x0, _mm256_loadu_si256((const __m256i *)(w0 + 0))),
                                         _mm256_maddubs_epi16(x1, _mm256_loadu_si256((const __m256i *)(w0 + 32)))),
                        _mm256_add_epi16(_mm256_maddubs_epi16(x2, _mm256_loadu_si256((const __m256i *)(w0 + 64))),
                                         _mm256_maddubs_epi16(x3, _mm256_loadu_si256((const __m256i *)(w0 + 96)))));
                    const __m256i t1 = _mm256_add_epi16(
                        _mm256_add_epi16(_mm256_maddubs_epi16(x0, _mm256_loadu_si256((const __m256i *)(w1 + 0))),
                                         _mm256_maddubs_epi16(x1, _mm256_loadu_si256((const __m256i *)(w1 + 32)))),
                        _mm256_add_epi16(_mm256_maddubs_epi16(x2, _mm256_loadu_si256((const __m256i *)(w1 + 64))),
                                         _mm256_maddubs_epi16(x3, _mm256_loadu_si256((const __m256i *)(w1 + 96)))));
                    a0 = _mm256_add_epi32(a0, _mm256_madd_epi16(t0, ones));
                    a1 = _mm256_add_epi32(a1, _mm256_madd_epi16(t1, ones));
                }
            }
            for (; kg < k4; kg++, w0 += 32, w1 += 32) {
                const __m256i xv = _mm256_set1_epi32((int)xq[kg]);
                a0 = _mm256_add_epi32(a0, _mm256_madd_epi16(_mm256_maddubs_epi16(xv, _mm256_loadu_si256((const __m256i *)w0)), ones));
                a1 = _mm256_add_epi32(a1, _mm256_madd_epi16(_mm256_maddubs_epi16(xv, _mm256_loadu_si256((const __m256i *)w1)), ones));
            }
            const int cols0 = out - o < 8 ? out - o : 8;
            const int cols1 = out - (o + 8) < 8 ? out - (o + 8) : 8;
            __m256 b0v = _mm256_setzero_ps(), b1v = _mm256_setzero_ps();
            if (bias) {
                if (cols0 == 8) b0v = _mm256_loadu_ps(bias + o);
                else if (cols0 > 0) memcpy(bias_z, bias + o, sizeof(float) * (size_t)cols0), b0v = _mm256_loadu_ps(bias_z);
                if (cols1 == 8) b1v = _mm256_loadu_ps(bias + o + 8);
                else if (cols1 > 0) memcpy(bias_z, bias + o + 8, sizeof(float) * (size_t)cols1), b1v = _mm256_loadu_ps(bias_z);
            }
            serce_store_q8_avx2(y + o, cols0,
                                _mm256_fmadd_ps(_mm256_mul_ps(vsx, _mm256_loadu_ps(sw + o)), _mm256_cvtepi32_ps(a0),
                                                _mm256_fmadd_ps(vmn, _mm256_loadu_ps(wcs + o), b0v)),
                                add_no_bias);
            if (cols1 > 0)
                serce_store_q8_avx2(y + o + 8, cols1,
                                    _mm256_fmadd_ps(_mm256_mul_ps(vsx, _mm256_loadu_ps(sw + o + 8)), _mm256_cvtepi32_ps(a1),
                                                    _mm256_fmadd_ps(vmn, _mm256_loadu_ps(wcs + o + 8), b1v)),
                                    add_no_bias);
        }
        if (o < out_pad) {
            int32_t acc[8];
            const int8_t *w0 = wp0 + (size_t)o * k4 * 4;
            if (is_s6) serce_qgemm_w6_1x8_avx2(xq, k4, w0, acc);
            else serce_qgemm_w8_1x8_avx2(xq, k4, w0, acc);
            const int cols = out - o < 8 ? out - o : 8;
            __m256 b0v = _mm256_setzero_ps();
            if (bias) {
                if (cols == 8) b0v = _mm256_loadu_ps(bias + o);
                else memcpy(bias_z, bias + o, sizeof(float) * (size_t)cols), b0v = _mm256_loadu_ps(bias_z);
            }
            serce_store_q8_avx2(y + o, cols,
                                _mm256_fmadd_ps(_mm256_mul_ps(vsx, _mm256_loadu_ps(sw + o)),
                                                _mm256_cvtepi32_ps(_mm256_loadu_si256((const __m256i *)acc)),
                                                _mm256_fmadd_ps(vmn, _mm256_loadu_ps(wcs + o), b0v)),
                                add_no_bias);
        }
        if (xq != stack_x) free(xq);
        return;
    }

    const int M_BLK = k4 <= 64 ? 66 : (k4 <= 128 ? 36 : (k4 <= 192 ? 24 : 12));
    uint32_t stack_xq[4608];
    float xmin[66], sx[66];
    const size_t need_xq = (size_t)M_BLK * (size_t)k4;
    uint32_t *xq = need_xq <= 4608 ? stack_xq : malloc(sizeof(uint32_t) * need_xq);
    if (!xq) return;

    for (int t0 = 0; t0 < T; t0 += M_BLK) {
        const int rows = T - t0 < M_BLK ? T - t0 : M_BLK;
        serce_qx_u7_avx2(x + (size_t)t0 * in, rows, in, xq, xmin, sx);
        float *y_base = y + (size_t)t0 * out;
        for (int o = 0; o < out_pad; o += 8) {
            const int cols = out - o < 8 ? out - o : 8;
            const int8_t *wpp = wp0 + (size_t)o * k4 * 4;
            const __m256 swv = _mm256_loadu_ps(sw + o), csv = _mm256_loadu_ps(wcs + o);
            __m256 bv = _mm256_setzero_ps();
            if (bias) {
                if (cols == 8) bv = _mm256_loadu_ps(bias + o);
                else memcpy(bias_z, bias + o, sizeof(float) * (size_t)cols), bv = _mm256_loadu_ps(bias_z);
            }
            int t = 0;
            if (cols == 8 && !add_no_bias) {
                if (is_s6) {
#if defined(__x86_64__)
                    int32_t acc6[6][8];
                    for (; t + 6 <= rows; t += 6) {
                        serce_qgemm_w6_6x8_avx2(xq + (size_t)t * k4, k4, wpp, acc6);
                        serce_dequant_q8_fast_avx2(y_base + (size_t)t * out + o, out, 6, acc6, xmin + t, sx + t, swv, csv, bv);
                    }
#endif
                    int32_t acc4[4][8];
                    if (t + 4 <= rows) {
                        serce_qgemm_w6_4x8_avx2(xq + (size_t)t * k4, k4, wpp, acc4);
                        serce_dequant_q8_fast_avx2(y_base + (size_t)t * out + o, out, 4, acc4, xmin + t, sx + t, swv, csv, bv);
                        t += 4;
                    }
                    int32_t acc1[1][8];
                    for (; t < rows; t++) {
                        serce_qgemm_w6_1x8_avx2(xq + (size_t)t * k4, k4, wpp, acc1[0]);
                        serce_dequant_q8_fast_avx2(y_base + (size_t)t * out + o, out, 1, acc1, xmin + t, sx + t, swv, csv, bv);
                    }
                } else {
                    int32_t acc8[8][8];
                    for (; t + 8 <= rows; t += 8) {
                        serce_qgemm_w8_8x8_avx2(xq + (size_t)t * k4, k4, wpp, acc8);
                        serce_dequant_q8_fast_avx2(y_base + (size_t)t * out + o, out, 8, acc8, xmin + t, sx + t, swv, csv, bv);
                    }
                    int32_t acc4[4][8];
                    if (t + 4 <= rows) {
                        serce_qgemm_w8_4x8_avx2(xq + (size_t)t * k4, k4, wpp, acc4);
                        serce_dequant_q8_fast_avx2(y_base + (size_t)t * out + o, out, 4, acc4, xmin + t, sx + t, swv, csv, bv);
                        t += 4;
                    }
                    int32_t acc1[1][8];
                    for (; t < rows; t++) {
                        serce_qgemm_w8_1x8_avx2(xq + (size_t)t * k4, k4, wpp, acc1[0]);
                        serce_dequant_q8_fast_avx2(y_base + (size_t)t * out + o, out, 1, acc1, xmin + t, sx + t, swv, csv, bv);
                    }
                }
            } else if (is_s6) {
#if defined(__x86_64__)
                int32_t acc6[6][8];
                for (; t + 6 <= rows; t += 6) {
                    serce_qgemm_w6_6x8_avx2(xq + (size_t)t * k4, k4, wpp, acc6);
                    serce_dequant_q8_avx2(y_base + (size_t)t * out + o, out, 6, cols, acc6, xmin + t, sx + t, swv, csv, bv, add_no_bias);
                }
#endif
                int32_t acc4[4][8];
                if (t + 4 <= rows) {
                    serce_qgemm_w6_4x8_avx2(xq + (size_t)t * k4, k4, wpp, acc4);
                    serce_dequant_q8_avx2(y_base + (size_t)t * out + o, out, 4, cols, acc4, xmin + t, sx + t, swv, csv, bv, add_no_bias);
                    t += 4;
                }
                int32_t acc1[1][8];
                for (; t < rows; t++) {
                    serce_qgemm_w6_1x8_avx2(xq + (size_t)t * k4, k4, wpp, acc1[0]);
                    serce_dequant_q8_avx2(y_base + (size_t)t * out + o, out, 1, cols, acc1, xmin + t, sx + t, swv, csv, bv, add_no_bias);
                }
            } else {
                int32_t acc8[8][8];
                for (; t + 8 <= rows; t += 8) {
                    serce_qgemm_w8_8x8_avx2(xq + (size_t)t * k4, k4, wpp, acc8);
                    serce_dequant_q8_avx2(y_base + (size_t)t * out + o, out, 8, cols, acc8, xmin + t, sx + t, swv, csv, bv, add_no_bias);
                }
                int32_t acc4[4][8];
                if (t + 4 <= rows) {
                    serce_qgemm_w8_4x8_avx2(xq + (size_t)t * k4, k4, wpp, acc4);
                    serce_dequant_q8_avx2(y_base + (size_t)t * out + o, out, 4, cols, acc4, xmin + t, sx + t, swv, csv, bv, add_no_bias);
                    t += 4;
                }
                int32_t acc1[1][8];
                for (; t < rows; t++) {
                    serce_qgemm_w8_1x8_avx2(xq + (size_t)t * k4, k4, wpp, acc1[0]);
                    serce_dequant_q8_avx2(y_base + (size_t)t * out + o, out, 1, cols, acc1, xmin + t, sx + t, swv, csv, bv, add_no_bias);
                }
            }
        }
    }
    if (xq != stack_xq) free(xq);
}

#elif defined(__SSSE3__)
static inline void serce_qx_u7_sse(const float *restrict x, int T, int in, uint32_t *restrict xq,
                                   float *restrict xmin, float *restrict sx) {
    const int k4 = (in + 3) / 4;
    const __m128 v127 = _mm_set1_ps(127.0f), vz = _mm_setzero_ps();
    for (int t = 0; t < T; t++) {
        const float *xr = x + (size_t)t * in;
        uint8_t *dst = (uint8_t *)(xq + (size_t)t * k4);
        __m128 vmin = _mm_set1_ps(xr[0]), vmax = vmin;
        int i = 0;
        for (; i + 4 <= in; i += 4) {
            const __m128 v = _mm_loadu_ps(xr + i);
            vmin = _mm_min_ps(vmin, v);
            vmax = _mm_max_ps(vmax, v);
        }
        vmin = _mm_min_ps(vmin, _mm_movehl_ps(vmin, vmin));
        vmin = _mm_min_ss(vmin, _mm_shuffle_ps(vmin, vmin, 1));
        vmax = _mm_max_ps(vmax, _mm_movehl_ps(vmax, vmax));
        vmax = _mm_max_ss(vmax, _mm_shuffle_ps(vmax, vmax, 1));
        float mn = _mm_cvtss_f32(vmin), mx = _mm_cvtss_f32(vmax);
        for (; i < in; i++) {
            if (xr[i] < mn) mn = xr[i];
            if (xr[i] > mx) mx = xr[i];
        }
        const float range = mx - mn;
        xmin[t] = mn;
        sx[t] = range > 1e-12f ? range * (1.0f / 127.0f) : 0.0f;
        const float inv = range > 1e-12f ? 127.0f / range : 0.0f;
        const __m128 vmn = _mm_set1_ps(mn), vinv = _mm_set1_ps(inv);
        i = 0;
        for (; i + 8 <= in; i += 8) {
            const __m128 q0 = _mm_min_ps(_mm_max_ps(_mm_mul_ps(_mm_sub_ps(_mm_loadu_ps(xr + i), vmn), vinv), vz), v127);
            const __m128 q1 = _mm_min_ps(_mm_max_ps(_mm_mul_ps(_mm_sub_ps(_mm_loadu_ps(xr + i + 4), vmn), vinv), vz), v127);
            const __m128i p16 = _mm_packs_epi32(_mm_cvtps_epi32(q0), _mm_cvtps_epi32(q1));
            _mm_storel_epi64((__m128i *)(dst + i), _mm_packus_epi16(p16, p16));
        }
        for (; i < in; i++) {
            const int q = (int)lrintf((xr[i] - mn) * inv);
            dst[i] = (uint8_t)(q < 0 ? 0 : (q > 127 ? 127 : q));
        }
        for (; i < k4 * 4; i++) dst[i] = 0;
    }
}

static inline void serce_store_q4_sse(float *dst, int cols, __m128 v, int add_to_y) {
    if (cols == 4) {
        if (add_to_y) v = _mm_add_ps(v, _mm_loadu_ps(dst));
        _mm_storeu_ps(dst, v);
    } else {
        float tmp[4];
        _mm_storeu_ps(tmp, v);
        if (add_to_y)
            for (int c = 0; c < cols; c++) dst[c] += tmp[c];
        else
            memcpy(dst, tmp, sizeof(float) * (size_t)cols);
    }
}

static inline void serce_dequant_q4_sse(float *yr, int out, int rows, int cols, const int32_t acc[][4],
                                        const float *xmin, const float *sx, __m128 sw, __m128 cs, __m128 bv,
                                        int add_no_bias) {
    for (int r = 0; r < rows; r++) {
        const __m128 v = _mm_add_ps(_mm_mul_ps(_mm_mul_ps(_mm_set1_ps(sx[r]), sw),
                                               _mm_cvtepi32_ps(_mm_loadu_si128((const __m128i *)acc[r]))),
                                    _mm_add_ps(_mm_mul_ps(_mm_set1_ps(xmin[r]), cs), bv));
        serce_store_q4_sse(yr + (size_t)r * out, cols, v, add_no_bias);
    }
}

static __attribute__((noinline, unused)) void serce_qgemm_w6_5x4_ssse3(const uint32_t *restrict xr, int k4,
                                                                       const int8_t *restrict wp, int32_t out_acc[5][4]) {
    const __m128i ones = _mm_set1_epi16(1);
    __m128i s0 = _mm_setzero_si128(), s1 = s0, s2 = s0, s3 = s0, s4 = s0;
    const uint32_t *x0 = xr, *x1 = x0 + k4, *x2 = x1 + k4, *x3 = x2 + k4, *x4 = x3 + k4;
    int kg = 0;
    for (; kg + 4 <= k4; kg += 4) {
        __m128i p0, p1, p2, p3, p4;
        {
            const __m128i w = _mm_loadu_si128((const __m128i *)wp); wp += 16;
            p0 = _mm_maddubs_epi16(_mm_set1_epi32((int)x0[kg]), w);
            p1 = _mm_maddubs_epi16(_mm_set1_epi32((int)x1[kg]), w);
            p2 = _mm_maddubs_epi16(_mm_set1_epi32((int)x2[kg]), w);
            p3 = _mm_maddubs_epi16(_mm_set1_epi32((int)x3[kg]), w);
            p4 = _mm_maddubs_epi16(_mm_set1_epi32((int)x4[kg]), w);
        }
        for (int u = 1; u < 4; u++) {
            __asm__ volatile("" : "+r"(wp), "+x"(p0), "+x"(p1), "+x"(p2), "+x"(p3), "+x"(p4));
            const __m128i w = _mm_loadu_si128((const __m128i *)wp); wp += 16;
            p0 = _mm_add_epi16(p0, _mm_maddubs_epi16(_mm_set1_epi32((int)x0[kg + u]), w));
            p1 = _mm_add_epi16(p1, _mm_maddubs_epi16(_mm_set1_epi32((int)x1[kg + u]), w));
            p2 = _mm_add_epi16(p2, _mm_maddubs_epi16(_mm_set1_epi32((int)x2[kg + u]), w));
            p3 = _mm_add_epi16(p3, _mm_maddubs_epi16(_mm_set1_epi32((int)x3[kg + u]), w));
            p4 = _mm_add_epi16(p4, _mm_maddubs_epi16(_mm_set1_epi32((int)x4[kg + u]), w));
        }
        s0 = _mm_add_epi32(s0, _mm_madd_epi16(p0, ones));
        s1 = _mm_add_epi32(s1, _mm_madd_epi16(p1, ones));
        s2 = _mm_add_epi32(s2, _mm_madd_epi16(p2, ones));
        s3 = _mm_add_epi32(s3, _mm_madd_epi16(p3, ones));
        s4 = _mm_add_epi32(s4, _mm_madd_epi16(p4, ones));
    }
    for (; kg < k4; kg++, wp += 16) {
        const __m128i w = _mm_loadu_si128((const __m128i *)wp);
        s0 = _mm_add_epi32(s0, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x0[kg]), w), ones));
        s1 = _mm_add_epi32(s1, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x1[kg]), w), ones));
        s2 = _mm_add_epi32(s2, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x2[kg]), w), ones));
        s3 = _mm_add_epi32(s3, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x3[kg]), w), ones));
        s4 = _mm_add_epi32(s4, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x4[kg]), w), ones));
    }
    _mm_storeu_si128((__m128i *)out_acc[0], s0);
    _mm_storeu_si128((__m128i *)out_acc[1], s1);
    _mm_storeu_si128((__m128i *)out_acc[2], s2);
    _mm_storeu_si128((__m128i *)out_acc[3], s3);
    _mm_storeu_si128((__m128i *)out_acc[4], s4);
}

static __attribute__((noinline, unused)) void serce_qgemm_w8_8x4_ssse3(const uint32_t *restrict xr, int k4,
                                                                       const int8_t *restrict wp, int32_t out_acc[8][4]) {
    const __m128i ones = _mm_set1_epi16(1);
    __m128i s0 = _mm_setzero_si128(), s1 = s0, s2 = s0, s3 = s0, s4 = s0, s5 = s0, s6 = s0, s7 = s0;
    const uint32_t *x0 = xr, *x1 = x0 + k4, *x2 = x1 + k4, *x3 = x2 + k4;
    const uint32_t *x4 = x3 + k4, *x5 = x4 + k4, *x6 = x5 + k4, *x7 = x6 + k4;
    for (int kg = 0; kg < k4; kg++, wp += 16) {
        const __m128i w = _mm_loadu_si128((const __m128i *)wp);
        s0 = _mm_add_epi32(s0, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x0[kg]), w), ones));
        s1 = _mm_add_epi32(s1, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x1[kg]), w), ones));
        s2 = _mm_add_epi32(s2, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x2[kg]), w), ones));
        s3 = _mm_add_epi32(s3, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x3[kg]), w), ones));
        s4 = _mm_add_epi32(s4, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x4[kg]), w), ones));
        s5 = _mm_add_epi32(s5, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x5[kg]), w), ones));
        s6 = _mm_add_epi32(s6, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x6[kg]), w), ones));
        s7 = _mm_add_epi32(s7, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x7[kg]), w), ones));
    }
    _mm_storeu_si128((__m128i *)out_acc[0], s0);
    _mm_storeu_si128((__m128i *)out_acc[1], s1);
    _mm_storeu_si128((__m128i *)out_acc[2], s2);
    _mm_storeu_si128((__m128i *)out_acc[3], s3);
    _mm_storeu_si128((__m128i *)out_acc[4], s4);
    _mm_storeu_si128((__m128i *)out_acc[5], s5);
    _mm_storeu_si128((__m128i *)out_acc[6], s6);
    _mm_storeu_si128((__m128i *)out_acc[7], s7);
}

static __attribute__((noinline, unused)) void serce_qgemm_w8_4x4_ssse3(const uint32_t *restrict xr, int k4,
                                                                       const int8_t *restrict wp, int32_t out_acc[4][4]) {
    const __m128i ones = _mm_set1_epi16(1);
    __m128i s0 = _mm_setzero_si128(), s1 = s0, s2 = s0, s3 = s0;
    const uint32_t *x0 = xr, *x1 = x0 + k4, *x2 = x1 + k4, *x3 = x2 + k4;
    for (int kg = 0; kg < k4; kg++, wp += 16) {
        const __m128i w = _mm_loadu_si128((const __m128i *)wp);
        s0 = _mm_add_epi32(s0, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x0[kg]), w), ones));
        s1 = _mm_add_epi32(s1, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x1[kg]), w), ones));
        s2 = _mm_add_epi32(s2, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x2[kg]), w), ones));
        s3 = _mm_add_epi32(s3, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x3[kg]), w), ones));
    }
    _mm_storeu_si128((__m128i *)out_acc[0], s0);
    _mm_storeu_si128((__m128i *)out_acc[1], s1);
    _mm_storeu_si128((__m128i *)out_acc[2], s2);
    _mm_storeu_si128((__m128i *)out_acc[3], s3);
}

static __attribute__((noinline, unused)) void serce_qgemm_1x4_ssse3(const uint32_t *restrict x0, int k4,
                                                                    const int8_t *restrict wp, int is_s6,
                                                                    int32_t out_acc[4]) {
    const __m128i ones = _mm_set1_epi16(1);
    __m128i s0 = _mm_setzero_si128();
    int kg = 0;
    if (is_s6) {
        for (; kg + 4 <= k4; kg += 4, wp += 64) {
            const __m128i p = _mm_add_epi16(
                _mm_add_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x0[kg + 0]), _mm_loadu_si128((const __m128i *)(wp + 0))),
                              _mm_maddubs_epi16(_mm_set1_epi32((int)x0[kg + 1]), _mm_loadu_si128((const __m128i *)(wp + 16)))),
                _mm_add_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x0[kg + 2]), _mm_loadu_si128((const __m128i *)(wp + 32))),
                              _mm_maddubs_epi16(_mm_set1_epi32((int)x0[kg + 3]), _mm_loadu_si128((const __m128i *)(wp + 48)))));
            s0 = _mm_add_epi32(s0, _mm_madd_epi16(p, ones));
        }
    }
    for (; kg < k4; kg++, wp += 16)
        s0 = _mm_add_epi32(s0, _mm_madd_epi16(_mm_maddubs_epi16(_mm_set1_epi32((int)x0[kg]), _mm_loadu_si128((const __m128i *)wp)), ones));
    _mm_storeu_si128((__m128i *)out_acc, s0);
}

static inline void serce_linear_q_ssse3(const linear_t *l, const float *x, int T, float *y, const float *bias, int add_to_y) {
    const int in = l->in, k4 = (in + 3) / 4, out = l->out, out_pad = l->out_pad;
    const int is_s6 = l->qtype == SERCE_DT_S6_COL;
    const int add_no_bias = add_to_y && !bias;
    const int8_t *wp0 = l->qw;
    const float *sw = l->sw, *wcs = l->wcs;
    float bias_z[4] = {0};

    const int M_BLK = k4 <= 64 ? 65 : (k4 <= 128 ? 35 : (k4 <= 192 ? 20 : 12));
    uint32_t stack_xq[4608];
    float xmin[65], sx[65];
    const size_t need_xq = (size_t)M_BLK * (size_t)k4;
    uint32_t *xq = need_xq <= 4608 ? stack_xq : malloc(sizeof(uint32_t) * need_xq);
    if (!xq) return;

    for (int t0 = 0; t0 < T; t0 += M_BLK) {
        const int rows = T - t0 < M_BLK ? T - t0 : M_BLK;
        serce_qx_u7_sse(x + (size_t)t0 * in, rows, in, xq, xmin, sx);
        float *y_base = y + (size_t)t0 * out;
        for (int o = 0; o < out_pad; o += 4) {
            const int cols = out - o < 4 ? out - o : 4;
            const int8_t *wpp = wp0 + (size_t)o * k4 * 4;
            const __m128 swv = _mm_loadu_ps(sw + o), csv = _mm_loadu_ps(wcs + o);
            __m128 bv = _mm_setzero_ps();
            if (bias) {
                if (cols == 4) bv = _mm_loadu_ps(bias + o);
                else memcpy(bias_z, bias + o, sizeof(float) * (size_t)cols), bv = _mm_loadu_ps(bias_z);
            }
            int t = 0;
            if (is_s6) {
                int32_t acc5[5][4];
                for (; t + 5 <= rows; t += 5) {
                    serce_qgemm_w6_5x4_ssse3(xq + (size_t)t * k4, k4, wpp, acc5);
                    serce_dequant_q4_sse(y_base + (size_t)t * out + o, out, 5, cols, acc5, xmin + t, sx + t, swv, csv, bv, add_no_bias);
                }
                int32_t acc1[1][4];
                for (; t < rows; t++) {
                    serce_qgemm_1x4_ssse3(xq + (size_t)t * k4, k4, wpp, 1, acc1[0]);
                    serce_dequant_q4_sse(y_base + (size_t)t * out + o, out, 1, cols, acc1, xmin + t, sx + t, swv, csv, bv, add_no_bias);
                }
            } else {
                int32_t acc8[8][4];
                for (; t + 8 <= rows; t += 8) {
                    serce_qgemm_w8_8x4_ssse3(xq + (size_t)t * k4, k4, wpp, acc8);
                    serce_dequant_q4_sse(y_base + (size_t)t * out + o, out, 8, cols, acc8, xmin + t, sx + t, swv, csv, bv, add_no_bias);
                }
                int32_t acc4[4][4];
                if (t + 4 <= rows) {
                    serce_qgemm_w8_4x4_ssse3(xq + (size_t)t * k4, k4, wpp, acc4);
                    serce_dequant_q4_sse(y_base + (size_t)t * out + o, out, 4, cols, acc4, xmin + t, sx + t, swv, csv, bv, add_no_bias);
                    t += 4;
                }
                int32_t acc1[1][4];
                for (; t < rows; t++) {
                    serce_qgemm_1x4_ssse3(xq + (size_t)t * k4, k4, wpp, 0, acc1[0]);
                    serce_dequant_q4_sse(y_base + (size_t)t * out + o, out, 1, cols, acc1, xmin + t, sx + t, swv, csv, bv, add_no_bias);
                }
            }
        }
    }
    if (xq != stack_xq) free(xq);
}

#elif defined(__SSE2__)
static inline void serce_qx_s16_sse2(const float *restrict x, int T, int in, uint32_t *restrict xq, float *restrict sx) {
    const int k2 = (in + 1) / 2;
    const __m128 sign_mask = _mm_castsi128_ps(_mm_set1_epi32(0x7fffffff));
    const __m128 v127 = _mm_set1_ps(127.0f), vn127 = _mm_set1_ps(-127.0f);
    for (int t = 0; t < T; t++) {
        const float *xr = x + (size_t)t * in;
        int16_t *dst = (int16_t *)(xq + (size_t)t * k2);
        __m128 vm = _mm_set1_ps(1e-12f);
        int i = 0;
        for (; i + 4 <= in; i += 4) vm = _mm_max_ps(vm, _mm_and_ps(_mm_loadu_ps(xr + i), sign_mask));
        vm = _mm_max_ps(vm, _mm_movehl_ps(vm, vm));
        vm = _mm_max_ss(vm, _mm_shuffle_ps(vm, vm, 1));
        float amax = _mm_cvtss_f32(vm);
        for (; i < in; i++) {
            const float v = fabsf(xr[i]);
            if (v > amax) amax = v;
        }
        sx[t] = amax * (1.0f / 127.0f);
        const float inv = 127.0f / amax;
        const __m128 vinv = _mm_set1_ps(inv);
        i = 0;
        for (; i + 8 <= in; i += 8) {
            const __m128 q0 = _mm_min_ps(_mm_max_ps(_mm_mul_ps(_mm_loadu_ps(xr + i), vinv), vn127), v127);
            const __m128 q1 = _mm_min_ps(_mm_max_ps(_mm_mul_ps(_mm_loadu_ps(xr + i + 4), vinv), vn127), v127);
            _mm_storeu_si128((__m128i *)(dst + i), _mm_packs_epi32(_mm_cvtps_epi32(q0), _mm_cvtps_epi32(q1)));
        }
        for (; i < in; i++) {
            const int q = (int)lrintf(xr[i] * inv);
            dst[i] = (int16_t)(q > 127 ? 127 : (q < -127 ? -127 : q));
        }
        if (i < k2 * 2) dst[i] = 0;
    }
}

static inline void serce_store_q8_sse2(float *dst, int cols, __m128 v0, __m128 v1, int add_to_y) {
    if (cols == 8) {
        if (add_to_y) {
            v0 = _mm_add_ps(v0, _mm_loadu_ps(dst));
            v1 = _mm_add_ps(v1, _mm_loadu_ps(dst + 4));
        }
        _mm_storeu_ps(dst, v0);
        _mm_storeu_ps(dst + 4, v1);
    } else {
        float tmp[8];
        _mm_storeu_ps(tmp, v0);
        _mm_storeu_ps(tmp + 4, v1);
        if (add_to_y)
            for (int c = 0; c < cols; c++) dst[c] += tmp[c];
        else
            memcpy(dst, tmp, sizeof(float) * (size_t)cols);
    }
}

static inline void serce_dequant_q8_sse2(float *yr, int out, int rows, int cols, const int32_t acc[][8],
                                         const float *sx, __m128 sw0, __m128 sw1, __m128 b0v, __m128 b1v,
                                         int add_no_bias) {
    for (int r = 0; r < rows; r++) {
        const __m128 vsx = _mm_set1_ps(sx[r]);
        const __m128 v0 = _mm_add_ps(_mm_mul_ps(_mm_mul_ps(vsx, sw0), _mm_cvtepi32_ps(_mm_loadu_si128((const __m128i *)acc[r]))), b0v);
        const __m128 v1 = _mm_add_ps(_mm_mul_ps(_mm_mul_ps(vsx, sw1), _mm_cvtepi32_ps(_mm_loadu_si128((const __m128i *)(acc[r] + 4)))), b1v);
        serce_store_q8_sse2(yr + (size_t)r * out, cols, v0, v1, add_no_bias);
    }
}

static __attribute__((noinline, unused)) void serce_qgemm_w8_5x8_sse2(const uint32_t *restrict xr, int k2,
                                                                      const int16_t *restrict wp, int32_t out_acc[5][8]) {
    __m128i s00 = _mm_setzero_si128(), s01 = s00, s10 = s00, s11 = s00, s20 = s00, s21 = s00;
    __m128i s30 = s00, s31 = s00, s40 = s00, s41 = s00;
    const uint32_t *x0 = xr, *x1 = x0 + k2, *x2 = x1 + k2, *x3 = x2 + k2, *x4 = x3 + k2;
    for (int kg = 0; kg < k2; kg++, wp += 16) {
        const __m128i w0 = _mm_loadu_si128((const __m128i *)wp);
        const __m128i w1 = _mm_loadu_si128((const __m128i *)(wp + 8));
        __m128i xv;
        xv = _mm_set1_epi32((int)x0[kg]); s00 = _mm_add_epi32(s00, _mm_madd_epi16(xv, w0)); s01 = _mm_add_epi32(s01, _mm_madd_epi16(xv, w1));
        xv = _mm_set1_epi32((int)x1[kg]); s10 = _mm_add_epi32(s10, _mm_madd_epi16(xv, w0)); s11 = _mm_add_epi32(s11, _mm_madd_epi16(xv, w1));
        xv = _mm_set1_epi32((int)x2[kg]); s20 = _mm_add_epi32(s20, _mm_madd_epi16(xv, w0)); s21 = _mm_add_epi32(s21, _mm_madd_epi16(xv, w1));
        xv = _mm_set1_epi32((int)x3[kg]); s30 = _mm_add_epi32(s30, _mm_madd_epi16(xv, w0)); s31 = _mm_add_epi32(s31, _mm_madd_epi16(xv, w1));
        xv = _mm_set1_epi32((int)x4[kg]); s40 = _mm_add_epi32(s40, _mm_madd_epi16(xv, w0)); s41 = _mm_add_epi32(s41, _mm_madd_epi16(xv, w1));
    }
    _mm_storeu_si128((__m128i *)&out_acc[0][0], s00); _mm_storeu_si128((__m128i *)&out_acc[0][4], s01);
    _mm_storeu_si128((__m128i *)&out_acc[1][0], s10); _mm_storeu_si128((__m128i *)&out_acc[1][4], s11);
    _mm_storeu_si128((__m128i *)&out_acc[2][0], s20); _mm_storeu_si128((__m128i *)&out_acc[2][4], s21);
    _mm_storeu_si128((__m128i *)&out_acc[3][0], s30); _mm_storeu_si128((__m128i *)&out_acc[3][4], s31);
    _mm_storeu_si128((__m128i *)&out_acc[4][0], s40); _mm_storeu_si128((__m128i *)&out_acc[4][4], s41);
}

static __attribute__((noinline, unused)) void serce_qgemm_1x8_sse2(const uint32_t *restrict x0, int k2,
                                                                   const int16_t *restrict wp, int32_t out_acc[8]) {
    __m128i s0 = _mm_setzero_si128(), s1 = s0;
    for (int kg = 0; kg < k2; kg++, wp += 16) {
        const __m128i xv = _mm_set1_epi32((int)x0[kg]);
        s0 = _mm_add_epi32(s0, _mm_madd_epi16(xv, _mm_loadu_si128((const __m128i *)wp)));
        s1 = _mm_add_epi32(s1, _mm_madd_epi16(xv, _mm_loadu_si128((const __m128i *)(wp + 8))));
    }
    _mm_storeu_si128((__m128i *)&out_acc[0], s0);
    _mm_storeu_si128((__m128i *)&out_acc[4], s1);
}

static inline void serce_linear_q_sse2(const linear_t *l, const float *x, int T, float *y, const float *bias, int add_to_y) {
    const int in = l->in, k2 = (in + 1) / 2, out = l->out, out_pad = l->out_pad;
    const int add_no_bias = add_to_y && !bias;
    const int16_t *wp0 = (const int16_t *)l->qw;
    const float *sw = l->sw;
    float bias_z[8] = {0};

    const int M_BLK = k2 <= 64 ? 65 : (k2 <= 128 ? 35 : (k2 <= 192 ? 20 : 12));
    uint32_t stack_xq[4608];
    float sx[65];
    const size_t need_xq = (size_t)M_BLK * (size_t)k2;
    uint32_t *xq = need_xq <= 4608 ? stack_xq : malloc(sizeof(uint32_t) * need_xq);
    if (!xq) return;

    for (int t0 = 0; t0 < T; t0 += M_BLK) {
        const int rows = T - t0 < M_BLK ? T - t0 : M_BLK;
        serce_qx_s16_sse2(x + (size_t)t0 * in, rows, in, xq, sx);
        float *y_base = y + (size_t)t0 * out;
        for (int o = 0; o < out_pad; o += 8) {
            const int cols = out - o < 8 ? out - o : 8;
            const int16_t *wpp = wp0 + (size_t)o * k2 * 2;
            const __m128 sw0 = _mm_loadu_ps(sw + o), sw1 = _mm_loadu_ps(sw + o + 4);
            __m128 b0v = _mm_setzero_ps(), b1v = b0v;
            if (bias) {
                if (cols == 8) b0v = _mm_loadu_ps(bias + o), b1v = _mm_loadu_ps(bias + o + 4);
                else {
                    memcpy(bias_z, bias + o, sizeof(float) * (size_t)cols);
                    b0v = _mm_loadu_ps(bias_z), b1v = _mm_loadu_ps(bias_z + 4);
                }
            }
            int t = 0;
            int32_t acc5[5][8];
            for (; t + 5 <= rows; t += 5) {
                serce_qgemm_w8_5x8_sse2(xq + (size_t)t * k2, k2, wpp, acc5);
                serce_dequant_q8_sse2(y_base + (size_t)t * out + o, out, 5, cols, acc5, sx + t, sw0, sw1, b0v, b1v, add_no_bias);
            }
            int32_t acc1[1][8];
            for (; t < rows; t++) {
                serce_qgemm_1x8_sse2(xq + (size_t)t * k2, k2, wpp, acc1[0]);
                serce_dequant_q8_sse2(y_base + (size_t)t * out + o, out, 1, cols, acc1, sx + t, sw0, sw1, b0v, b1v, add_no_bias);
            }
        }
    }
    if (xq != stack_xq) free(xq);
}

#elif defined(__aarch64__) && defined(__ARM_FEATURE_DOTPROD)
static inline void serce_qx_s8_neon(const float *x, int T, int in, int kpad, int8_t *xq, float *sx) {
    const float32x4_t vhalf = vdupq_n_f32(0.5f), vmhalf = vdupq_n_f32(-0.5f), vz = vdupq_n_f32(0.0f);
    for (int t = 0; t < T; t++) {
        const float *xr = x + (size_t)t * in;
        int8_t *dst = xq + (size_t)t * kpad;
        float32x4_t vm = vdupq_n_f32(1e-12f);
        int i = 0;
        for (; i + 4 <= in; i += 4) vm = vmaxq_f32(vm, vabsq_f32(vld1q_f32(xr + i)));
        float amax = vmaxvq_f32(vm);
        for (; i < in; i++) {
            const float v = fabsf(xr[i]);
            if (v > amax) amax = v;
        }
        sx[t] = amax / 127.0f;
        const float inv = 127.0f / amax;
        const float32x4_t vinv = vdupq_n_f32(inv);
        i = 0;
        for (; i + 8 <= in; i += 8) {
            const float32x4_t f0 = vmulq_f32(vld1q_f32(xr + i), vinv);
            const float32x4_t f1 = vmulq_f32(vld1q_f32(xr + i + 4), vinv);
            const int32x4_t q0 = vcvtq_s32_f32(vaddq_f32(f0, vbslq_f32(vcltq_f32(f0, vz), vmhalf, vhalf)));
            const int32x4_t q1 = vcvtq_s32_f32(vaddq_f32(f1, vbslq_f32(vcltq_f32(f1, vz), vmhalf, vhalf)));
            const int16x8_t p16 = vcombine_s16(vqmovn_s32(q0), vqmovn_s32(q1));
            vst1_s8(dst + i, vqmovn_s16(p16));
        }
        for (; i < in; i++) {
            int q = (int)lrintf(xr[i] * inv);
            dst[i] = (int8_t)(q > 127 ? 127 : (q < -127 ? -127 : q));
        }
        for (; i < kpad; i++) dst[i] = 0;
    }
}

static inline void serce_linear_q_sdot(const linear_t *l, const float *x, int T, float *y, const float *bias, int add_to_y) {
    const int k4 = (l->in + 3) / 4, out = l->out, out_pad = l->out_pad;
    int8_t stack_xq[16384];
    float stack_sx[512];
    const size_t xq_n = (size_t)T * (size_t)(k4 * 4);
    int8_t *xq = xq_n <= 16384 ? stack_xq : malloc(xq_n);
    float *sx = T <= 512 ? stack_sx : malloc(sizeof(float) * (size_t)T);
    if (!xq || !sx) {
        if (xq != stack_xq) free(xq);
        if (sx != stack_sx) free(sx);
        return;
    }
    serce_qx_s8_neon(x, T, l->in, k4 * 4, xq, sx);
    const float *sw = l->sw;
    float bias_z[8] = {0};
    int t = 0;
    for (; t + 4 <= T; t += 4) {
        const int8_t *xr = xq + (size_t)t * k4 * 4;
        float *yr = y + (size_t)t * out;
        for (int o = 0; o < out_pad; o += 8) {
            const int cols = out - o < 8 ? out - o : 8;
            const int8_t *wp = l->qw + (size_t)o * k4 * 4;
            int32x4_t a00 = vdupq_n_s32(0), a01 = a00, a10 = a00, a11 = a00;
            int32x4_t a20 = a00, a21 = a00, a30 = a00, a31 = a00;
            for (int kg = 0; kg < k4; kg++, wp += 32) {
                const int8x16_t w0 = vld1q_s8(wp);
                const int8x16_t w1 = vld1q_s8(wp + 16);
                int8x16_t xv;
                xv = vreinterpretq_s8_u32(vld1q_dup_u32((const uint32_t *)(xr + 0 * k4 * 4 + kg * 4)));
                a00 = vdotq_s32(a00, w0, xv); a01 = vdotq_s32(a01, w1, xv);
                xv = vreinterpretq_s8_u32(vld1q_dup_u32((const uint32_t *)(xr + 1 * k4 * 4 + kg * 4)));
                a10 = vdotq_s32(a10, w0, xv); a11 = vdotq_s32(a11, w1, xv);
                xv = vreinterpretq_s8_u32(vld1q_dup_u32((const uint32_t *)(xr + 2 * k4 * 4 + kg * 4)));
                a20 = vdotq_s32(a20, w0, xv); a21 = vdotq_s32(a21, w1, xv);
                xv = vreinterpretq_s8_u32(vld1q_dup_u32((const uint32_t *)(xr + 3 * k4 * 4 + kg * 4)));
                a30 = vdotq_s32(a30, w0, xv); a31 = vdotq_s32(a31, w1, xv);
            }
            float32x4_t b0v = vdupq_n_f32(0.0f), b1v = b0v;
            if (bias) {
                if (cols == 8) b0v = vld1q_f32(bias + o), b1v = vld1q_f32(bias + o + 4);
                else {
                    memcpy(bias_z, bias + o, sizeof(float) * (size_t)cols);
                    b0v = vld1q_f32(bias_z), b1v = vld1q_f32(bias_z + 4);
                }
            }
            const float32x4_t sw0 = vld1q_f32(sw + o), sw1 = vld1q_f32(sw + o + 4);
            const int32x4_t acc[4][2] = {{a00, a01}, {a10, a11}, {a20, a21}, {a30, a31}};
            for (int r = 0; r < 4; r++) {
                const float32x4_t vsx = vdupq_n_f32(sx[t + r]);
                float32x4_t v0 = vmlaq_f32(b0v, vcvtq_f32_s32(acc[r][0]), vmulq_f32(vsx, sw0));
                float32x4_t v1 = vmlaq_f32(b1v, vcvtq_f32_s32(acc[r][1]), vmulq_f32(vsx, sw1));
                float *dst = yr + (size_t)r * out + o;
                if (cols == 8) {
                    if (add_to_y && !bias) v0 = vaddq_f32(v0, vld1q_f32(dst)), v1 = vaddq_f32(v1, vld1q_f32(dst + 4));
                    vst1q_f32(dst, v0); vst1q_f32(dst + 4, v1);
                } else {
                    float tmp[8]; vst1q_f32(tmp, v0); vst1q_f32(tmp + 4, v1);
                    if (add_to_y && !bias) for (int c = 0; c < cols; c++) dst[c] += tmp[c];
                    else memcpy(dst, tmp, sizeof(float) * (size_t)cols);
                }
            }
        }
    }
    for (; t < T; t++) {
        const int8_t *xr = xq + (size_t)t * k4 * 4;
        float *yr = y + (size_t)t * out;
        const float32x4_t vsx = vdupq_n_f32(sx[t]);
        for (int o = 0; o < out_pad; o += 8) {
            const int cols = out - o < 8 ? out - o : 8;
            const int8_t *wp = l->qw + (size_t)o * k4 * 4;
            int32x4_t a0 = vdupq_n_s32(0), a1 = a0;
            for (int kg = 0; kg < k4; kg++, wp += 32) {
                const int8x16_t xv = vreinterpretq_s8_u32(vld1q_dup_u32((const uint32_t *)(xr + kg * 4)));
                a0 = vdotq_s32(a0, vld1q_s8(wp), xv);
                a1 = vdotq_s32(a1, vld1q_s8(wp + 16), xv);
            }
            float32x4_t b0v = vdupq_n_f32(0.0f), b1v = b0v;
            if (bias) {
                if (cols == 8) b0v = vld1q_f32(bias + o), b1v = vld1q_f32(bias + o + 4);
                else {
                    memcpy(bias_z, bias + o, sizeof(float) * (size_t)cols);
                    b0v = vld1q_f32(bias_z), b1v = vld1q_f32(bias_z + 4);
                }
            }
            float32x4_t v0 = vmlaq_f32(b0v, vcvtq_f32_s32(a0), vmulq_f32(vsx, vld1q_f32(sw + o)));
            float32x4_t v1 = vmlaq_f32(b1v, vcvtq_f32_s32(a1), vmulq_f32(vsx, vld1q_f32(sw + o + 4)));
            float *dst = yr + o;
            if (cols == 8) {
                if (add_to_y && !bias) v0 = vaddq_f32(v0, vld1q_f32(dst)), v1 = vaddq_f32(v1, vld1q_f32(dst + 4));
                vst1q_f32(dst, v0); vst1q_f32(dst + 4, v1);
            } else {
                float tmp[8]; vst1q_f32(tmp, v0); vst1q_f32(tmp + 4, v1);
                if (add_to_y && !bias) for (int c = 0; c < cols; c++) dst[c] += tmp[c];
                else memcpy(dst, tmp, sizeof(float) * (size_t)cols);
            }
        }
    }
    if (xq != stack_xq) free(xq);
    if (sx != stack_sx) free(sx);
}

#elif defined(__aarch64__) || defined(SERCE_ARMV7_NEON)
static inline void serce_qx_s8_neon(const float *x, int T, int in, int8_t *xq, float *sx) {
    const float32x4_t vhalf = vdupq_n_f32(0.5f), vmhalf = vdupq_n_f32(-0.5f), vz = vdupq_n_f32(0.0f);
    for (int t = 0; t < T; t++) {
        const float *xr = x + (size_t)t * in;
        int8_t *dst = xq + (size_t)t * in;
        float32x4_t vm = vdupq_n_f32(1e-12f);
        int i = 0;
        for (; i + 4 <= in; i += 4) vm = vmaxq_f32(vm, vabsq_f32(vld1q_f32(xr + i)));
        const float32x2_t m2 = vmax_f32(vget_low_f32(vm), vget_high_f32(vm));
        float amax = vget_lane_f32(vpmax_f32(m2, m2), 0);
        for (; i < in; i++) {
            const float v = fabsf(xr[i]);
            if (v > amax) amax = v;
        }
        sx[t] = amax / 127.0f;
        const float inv = 127.0f / amax;
        const float32x4_t vinv = vdupq_n_f32(inv);
        i = 0;
        for (; i + 8 <= in; i += 8) {
            const float32x4_t f0 = vmulq_f32(vld1q_f32(xr + i), vinv);
            const float32x4_t f1 = vmulq_f32(vld1q_f32(xr + i + 4), vinv);
            const int32x4_t q0 = vcvtq_s32_f32(vaddq_f32(f0, vbslq_f32(vcltq_f32(f0, vz), vmhalf, vhalf)));
            const int32x4_t q1 = vcvtq_s32_f32(vaddq_f32(f1, vbslq_f32(vcltq_f32(f1, vz), vmhalf, vhalf)));
            const int16x8_t p16 = vcombine_s16(vqmovn_s32(q0), vqmovn_s32(q1));
            vst1_s8(dst + i, vqmovn_s16(p16));
        }
        for (; i < in; i++) {
            int q = (int)lrintf(xr[i] * inv);
            dst[i] = (int8_t)(q > 127 ? 127 : (q < -127 ? -127 : q));
        }
    }
}

static inline void serce_linear_q_neon(const linear_t *l, const float *x, int T, float *y, const float *bias, int add_to_y) {
    const int in = l->in, out = l->out, out_pad = l->out_pad;
    const int is_s6 = l->qtype == SERCE_DT_S6_COL;
    const int add_no_bias = add_to_y && !bias;
    const int M_BLK = in <= 256 ? 64 : (in <= 512 ? 32 : 16);
    int8_t stack_xq[16384];
    float sx[64];
    const size_t need_xq = (size_t)M_BLK * (size_t)in;
    int8_t *xq = need_xq <= 16384 ? stack_xq : malloc(need_xq);
    if (!xq) return;
    const float *sw = l->sw;
    float bias_z[8] = {0};

    for (int t0 = 0; t0 < T; t0 += M_BLK) {
        const int rows = T - t0 < M_BLK ? T - t0 : M_BLK;
        serce_qx_s8_neon(x + (size_t)t0 * in, rows, in, xq, sx);
        float *y_base = y + (size_t)t0 * out;
        for (int o = 0; o < out_pad; o += 8) {
            const int cols = out - o < 8 ? out - o : 8;
            const int8_t *wp_base = l->qw + (size_t)o * in;
            float32x4_t b0v = vdupq_n_f32(0.0f), b1v = b0v;
            if (bias) {
                if (cols == 8) b0v = vld1q_f32(bias + o), b1v = vld1q_f32(bias + o + 4);
                else {
                    memcpy(bias_z, bias + o, sizeof(float) * (size_t)cols);
                    b0v = vld1q_f32(bias_z), b1v = vld1q_f32(bias_z + 4);
                }
            }
            const float32x4_t sw0 = vld1q_f32(sw + o), sw1 = vld1q_f32(sw + o + 4);
            int t = 0;
            for (; t + 4 <= rows; t += 4) {
                const int8_t *x0 = xq + (size_t)t * in, *x1 = x0 + in, *x2 = x1 + in, *x3 = x2 + in;
                const int8_t *wp = wp_base;
                int32x4_t a00 = vdupq_n_s32(0), a01 = a00, a10 = a00, a11 = a00;
                int32x4_t a20 = a00, a21 = a00, a30 = a00, a31 = a00;
                int i = 0;
                if (is_s6) {
                    for (; i + 8 <= in; i += 8) {
                        int16x8_t p0 = vdupq_n_s16(0), p1 = p0, p2 = p0, p3 = p0;
                        for (int u = 0; u < 8; u++, wp += 8) {
                            const int8x8_t w0 = vld1_s8(wp);
                            p0 = vmlal_s8(p0, w0, vld1_dup_s8(x0 + i + u));
                            p1 = vmlal_s8(p1, w0, vld1_dup_s8(x1 + i + u));
                            p2 = vmlal_s8(p2, w0, vld1_dup_s8(x2 + i + u));
                            p3 = vmlal_s8(p3, w0, vld1_dup_s8(x3 + i + u));
                        }
                        a00 = vaddw_s16(a00, vget_low_s16(p0)); a01 = vaddw_s16(a01, vget_high_s16(p0));
                        a10 = vaddw_s16(a10, vget_low_s16(p1)); a11 = vaddw_s16(a11, vget_high_s16(p1));
                        a20 = vaddw_s16(a20, vget_low_s16(p2)); a21 = vaddw_s16(a21, vget_high_s16(p2));
                        a30 = vaddw_s16(a30, vget_low_s16(p3)); a31 = vaddw_s16(a31, vget_high_s16(p3));
                    }
                } else {
                    for (; i + 2 <= in; i += 2, wp += 16) {
                        const int8x8_t w0 = vld1_s8(wp), w1 = vld1_s8(wp + 8);
                        int16x8_t p0 = vmull_s8(w0, vld1_dup_s8(x0 + i));
                        int16x8_t p1 = vmull_s8(w0, vld1_dup_s8(x1 + i));
                        int16x8_t p2 = vmull_s8(w0, vld1_dup_s8(x2 + i));
                        int16x8_t p3 = vmull_s8(w0, vld1_dup_s8(x3 + i));
                        p0 = vmlal_s8(p0, w1, vld1_dup_s8(x0 + i + 1));
                        p1 = vmlal_s8(p1, w1, vld1_dup_s8(x1 + i + 1));
                        p2 = vmlal_s8(p2, w1, vld1_dup_s8(x2 + i + 1));
                        p3 = vmlal_s8(p3, w1, vld1_dup_s8(x3 + i + 1));
                        a00 = vaddw_s16(a00, vget_low_s16(p0)); a01 = vaddw_s16(a01, vget_high_s16(p0));
                        a10 = vaddw_s16(a10, vget_low_s16(p1)); a11 = vaddw_s16(a11, vget_high_s16(p1));
                        a20 = vaddw_s16(a20, vget_low_s16(p2)); a21 = vaddw_s16(a21, vget_high_s16(p2));
                        a30 = vaddw_s16(a30, vget_low_s16(p3)); a31 = vaddw_s16(a31, vget_high_s16(p3));
                    }
                }
                for (; i < in; i++, wp += 8) {
                    const int8x8_t w0 = vld1_s8(wp);
                    const int16x8_t p0 = vmull_s8(w0, vld1_dup_s8(x0 + i));
                    const int16x8_t p1 = vmull_s8(w0, vld1_dup_s8(x1 + i));
                    const int16x8_t p2 = vmull_s8(w0, vld1_dup_s8(x2 + i));
                    const int16x8_t p3 = vmull_s8(w0, vld1_dup_s8(x3 + i));
                    a00 = vaddw_s16(a00, vget_low_s16(p0)); a01 = vaddw_s16(a01, vget_high_s16(p0));
                    a10 = vaddw_s16(a10, vget_low_s16(p1)); a11 = vaddw_s16(a11, vget_high_s16(p1));
                    a20 = vaddw_s16(a20, vget_low_s16(p2)); a21 = vaddw_s16(a21, vget_high_s16(p2));
                    a30 = vaddw_s16(a30, vget_low_s16(p3)); a31 = vaddw_s16(a31, vget_high_s16(p3));
                }
                const int32x4_t acc[4][2] = {{a00, a01}, {a10, a11}, {a20, a21}, {a30, a31}};
                float *yr = y_base + (size_t)t * out + o;
                for (int r = 0; r < 4; r++) {
                    const float32x4_t vsx = vdupq_n_f32(sx[t + r]);
                    float32x4_t v0 = vmlaq_f32(b0v, vcvtq_f32_s32(acc[r][0]), vmulq_f32(vsx, sw0));
                    float32x4_t v1 = vmlaq_f32(b1v, vcvtq_f32_s32(acc[r][1]), vmulq_f32(vsx, sw1));
                    float *dst = yr + (size_t)r * out;
                    if (cols == 8) {
                        if (add_no_bias) v0 = vaddq_f32(v0, vld1q_f32(dst)), v1 = vaddq_f32(v1, vld1q_f32(dst + 4));
                        vst1q_f32(dst, v0); vst1q_f32(dst + 4, v1);
                    } else {
                        float tmp[8]; vst1q_f32(tmp, v0); vst1q_f32(tmp + 4, v1);
                        if (add_no_bias) for (int c = 0; c < cols; c++) dst[c] += tmp[c];
                        else memcpy(dst, tmp, sizeof(float) * (size_t)cols);
                    }
                }
            }
            for (; t < rows; t++) {
                const int8_t *x0 = xq + (size_t)t * in;
                const int8_t *wp = wp_base;
                int32x4_t a0 = vdupq_n_s32(0), a1 = a0;
                int i = 0;
                if (is_s6) {
                    for (; i + 8 <= in; i += 8) {
                        int16x8_t p0 = vdupq_n_s16(0);
                        for (int u = 0; u < 8; u++, wp += 8) p0 = vmlal_s8(p0, vld1_s8(wp), vld1_dup_s8(x0 + i + u));
                        a0 = vaddw_s16(a0, vget_low_s16(p0)); a1 = vaddw_s16(a1, vget_high_s16(p0));
                    }
                } else {
                    for (; i + 2 <= in; i += 2, wp += 16) {
                        int16x8_t p0 = vmull_s8(vld1_s8(wp), vld1_dup_s8(x0 + i));
                        p0 = vmlal_s8(p0, vld1_s8(wp + 8), vld1_dup_s8(x0 + i + 1));
                        a0 = vaddw_s16(a0, vget_low_s16(p0)); a1 = vaddw_s16(a1, vget_high_s16(p0));
                    }
                }
                for (; i < in; i++, wp += 8) {
                    const int16x8_t p0 = vmull_s8(vld1_s8(wp), vld1_dup_s8(x0 + i));
                    a0 = vaddw_s16(a0, vget_low_s16(p0)); a1 = vaddw_s16(a1, vget_high_s16(p0));
                }
                const float32x4_t vsx = vdupq_n_f32(sx[t]);
                float32x4_t v0 = vmlaq_f32(b0v, vcvtq_f32_s32(a0), vmulq_f32(vsx, sw0));
                float32x4_t v1 = vmlaq_f32(b1v, vcvtq_f32_s32(a1), vmulq_f32(vsx, sw1));
                float *dst = y_base + (size_t)t * out + o;
                if (cols == 8) {
                    if (add_no_bias) v0 = vaddq_f32(v0, vld1q_f32(dst)), v1 = vaddq_f32(v1, vld1q_f32(dst + 4));
                    vst1q_f32(dst, v0); vst1q_f32(dst + 4, v1);
                } else {
                    float tmp[8]; vst1q_f32(tmp, v0); vst1q_f32(tmp + 4, v1);
                    if (add_no_bias) for (int c = 0; c < cols; c++) dst[c] += tmp[c];
                    else memcpy(dst, tmp, sizeof(float) * (size_t)cols);
                }
            }
        }
    }
    if (xq != stack_xq) free(xq);
}

#elif SERCE_ARMV6_SMLAD
static inline uint32_t serce_pack_s16x2(int q0, int q1) {
    return (uint32_t)(uint16_t)(int16_t)q0 | ((uint32_t)(uint16_t)(int16_t)q1 << 16);
}

static inline int serce_qround_s8(float v) {
    int q = (int)(v + (v >= 0.0f ? 0.5f : -0.5f));
    return q > 127 ? 127 : (q < -127 ? -127 : q);
}

static inline void serce_linear_q_armv6(const linear_t *l, const float *x, int T, float *y, const float *bias, int add_to_y) {
    const int in = l->in, out = l->out, out_pad = l->out_pad;
    const int k2 = (in + 1) / 2;
    const float *sw = l->sw;
    float stack_sx[256], stack_inv[256];
    float *sx = T <= 256 ? stack_sx : malloc(sizeof(float) * (size_t)T);
    float *invs = T <= 256 ? stack_inv : malloc(sizeof(float) * (size_t)T);
    if (!sx || !invs) {
        if (sx != stack_sx) free(sx);
        if (invs != stack_inv) free(invs);
        return;
    }
    for (int t = 0; t < T; t++) {
        const float *xr = x + (size_t)t * in;
        float amax = 1e-12f;
        for (int i = 0; i < in; i++) {
            const float v = fabsf(xr[i]);
            if (v > amax) amax = v;
        }
        sx[t] = amax * (1.0f / 127.0f);
        invs[t] = 127.0f / amax;
    }
    if (T == 1) {
        uint32_t stack_x[512];
        uint32_t *xp = k2 <= 512 ? stack_x : malloc(sizeof(uint32_t) * (size_t)k2);
        if (!xp) {
            if (sx != stack_sx) free(sx);
            if (invs != stack_inv) free(invs);
            return;
        }
        const float inv = invs[0], s_row = sx[0];
        for (int kg = 0; kg < k2; kg++) {
            const int i0 = kg * 2, i1 = i0 + 1;
            const int q0 = serce_qround_s8(x[i0] * inv);
            const int q1 = (i1 < in) ? serce_qround_s8(x[i1] * inv) : 0;
            xp[kg] = serce_pack_s16x2(q0, q1);
        }
        for (int o = 0; o < out_pad; o += 2) {
            const uint32_t *wp = (const uint32_t *)(l->qw + (size_t)(o / 2) * (size_t)k2 * 4);
            int32_t a0 = 0, a1 = 0;
            for (int kg = 0; kg < k2; kg++) {
                const uint32_t xv = xp[kg], p = wp[kg];
                int32_t w0, w1;
                __asm__("sxtb16 %0, %1" : "=r"(w0) : "r"(p));
                __asm__("sxtb16 %0, %1, ror #8" : "=r"(w1) : "r"(p));
                __asm__("smlad %0, %1, %2, %0" : "+r"(a0) : "r"(xv), "r"(w0));
                __asm__("smlad %0, %1, %2, %0" : "+r"(a1) : "r"(xv), "r"(w1));
            }
            const float v0 = (bias ? bias[o] : (add_to_y ? y[o] : 0.0f)) + (float)a0 * (s_row * sw[o]);
            y[o] = v0;
            if (o + 1 < out) {
                const float v1 = (bias ? bias[o + 1] : (add_to_y ? y[o + 1] : 0.0f)) + (float)a1 * (s_row * sw[o + 1]);
                y[o + 1] = v1;
            }
        }
        if (xp != stack_x) free(xp);
        if (sx != stack_sx) free(sx);
        if (invs != stack_inv) free(invs);
        return;
    }

    enum { M_BLK = 24, K_BLK = 192 }; /* xp=9.0 KB, acc2=192 B, wp<=384 B -> fits Pi 1 16 KB L1D */
    uint32_t xp[(M_BLK / 3) * (K_BLK / 2) * 3];
    int32_t acc2[M_BLK * 2];
    for (int t0 = 0; t0 < T; t0 += M_BLK) {
        const int rows = T - t0 < M_BLK ? T - t0 : M_BLK;
        const int groups = (rows + 2) / 3;
        for (int i0 = 0; i0 < in; i0 += K_BLK) {
            const int n = in - i0 < K_BLK ? in - i0 : K_BLK;
            const int kb = (n + 1) / 2;
            const int kg0 = i0 / 2;
            for (int g = 0; g < groups; g++) {
                const int r0 = g * 3;
                uint32_t *xg = xp + (size_t)g * (size_t)kb * 3;
                const float inv0 = invs[t0 + r0];
                const float inv1 = (r0 + 1 < rows) ? invs[t0 + r0 + 1] : 0.0f;
                const float inv2 = (r0 + 2 < rows) ? invs[t0 + r0 + 2] : 0.0f;
                const float *x0 = x + (size_t)(t0 + r0) * in + i0;
                const float *x1 = (r0 + 1 < rows) ? x0 + in : NULL;
                const float *x2 = (r0 + 2 < rows) ? x0 + 2 * in : NULL;
                for (int k = 0; k < kb; k++) {
                    const int j0 = k * 2, j1 = j0 + 1;
                    int q0 = serce_qround_s8(x0[j0] * inv0);
                    int q1 = (j1 < n) ? serce_qround_s8(x0[j1] * inv0) : 0;
                    xg[k * 3 + 0] = serce_pack_s16x2(q0, q1);
                    if (x1) {
                        q0 = serce_qround_s8(x1[j0] * inv1);
                        q1 = (j1 < n) ? serce_qround_s8(x1[j1] * inv1) : 0;
                        xg[k * 3 + 1] = serce_pack_s16x2(q0, q1);
                    } else xg[k * 3 + 1] = 0;
                    if (x2) {
                        q0 = serce_qround_s8(x2[j0] * inv2);
                        q1 = (j1 < n) ? serce_qround_s8(x2[j1] * inv2) : 0;
                        xg[k * 3 + 2] = serce_pack_s16x2(q0, q1);
                    } else xg[k * 3 + 2] = 0;
                }
            }
            for (int o = 0; o < out_pad; o += 2) {
                const uint32_t *wp = (const uint32_t *)(l->qw + (size_t)(o / 2) * (size_t)k2 * 4) + kg0;
                serce_qgemm_3x2_smlad(xp, wp, kb, acc2, 8, groups);
                const float sw0 = sw[o];
                const int has_o1 = o + 1 < out;
                const float sw1 = has_o1 ? sw[o + 1] : 0.0f;
                if (i0 == 0) {
                    const float b0 = bias ? bias[o] : 0.0f;
                    const float b1 = (bias && has_o1) ? bias[o + 1] : 0.0f;
                    for (int r = 0; r < rows; r++) {
                        const float s_row = sx[t0 + r];
                        float *yr = y + (size_t)(t0 + r) * out + o;
                        yr[0] = (bias ? b0 : (add_to_y ? yr[0] : 0.0f)) + (float)acc2[r * 2 + 0] * (s_row * sw0);
                        if (has_o1)
                            yr[1] = (bias ? b1 : (add_to_y ? yr[1] : 0.0f)) + (float)acc2[r * 2 + 1] * (s_row * sw1);
                    }
                } else {
                    for (int r = 0; r < rows; r++) {
                        const float s_row = sx[t0 + r];
                        float *yr = y + (size_t)(t0 + r) * out + o;
                        yr[0] += (float)acc2[r * 2 + 0] * (s_row * sw0);
                        if (has_o1) yr[1] += (float)acc2[r * 2 + 1] * (s_row * sw1);
                    }
                }
            }
        }
    }
    if (sx != stack_sx) free(sx);
    if (invs != stack_inv) free(invs);
}

#else
static inline void serce_linear_q_scalar(const linear_t *l, const float *x, int T, float *y, const float *bias, int add_to_y) {
    const int in = l->in, out = l->out, out_pad = l->out_pad;
    int8_t stack_xq[8192];
    int8_t *xq = (size_t)in <= 8192 ? stack_xq : malloc((size_t)in);
    if (!xq) return;
    for (int t = 0; t < T; t++) {
        const float *xr = x + (size_t)t * in;
        float *yr = y + (size_t)t * out;
        float amax = 1e-12f;
        for (int i = 0; i < in; i++) {
            const float v = fabsf(xr[i]);
            if (v > amax) amax = v;
        }
        const float sx = amax / 127.0f, inv = 127.0f / amax;
        for (int i = 0; i < in; i++) {
            int q = (int)lrintf(xr[i] * inv);
            xq[i] = (int8_t)(q > 127 ? 127 : (q < -127 ? -127 : q));
        }
        for (int o = 0; o < out_pad; o += 4) {
            const int cols = out - o < 4 ? out - o : 4;
            const int8_t *wp = l->qw + (size_t)o * in;
            int32_t a0 = 0, a1 = 0, a2 = 0, a3 = 0;
            for (int i = 0; i < in; i++, wp += 4) {
                const int32_t xi = xq[i];
                a0 += xi * wp[0];
                a1 += xi * wp[1];
                a2 += xi * wp[2];
                a3 += xi * wp[3];
            }
            const int32_t acc[4] = {a0, a1, a2, a3};
            for (int c = 0; c < cols; c++) {
                const float base = bias ? bias[o + c] : (add_to_y ? yr[o + c] : 0.0f);
                yr[o + c] = base + (float)acc[c] * (sx * l->sw[o + c]);
            }
        }
    }
    if (xq != stack_xq) free(xq);
}
#endif

static inline void serce_linear_q_dispatch(const linear_t *l, const float *x, int T, float *y, const float *bias, int add_to_y) {
    if (T <= 0 || l->in <= 0 || l->out <= 0) return;
#if defined(__AVX2__)
    serce_linear_q_avx2(l, x, T, y, bias, add_to_y);
#elif defined(__SSSE3__)
    serce_linear_q_ssse3(l, x, T, y, bias, add_to_y);
#elif defined(__SSE2__)
    serce_linear_q_sse2(l, x, T, y, bias, add_to_y);
#elif defined(__aarch64__) && defined(__ARM_FEATURE_DOTPROD)
    serce_linear_q_sdot(l, x, T, y, bias, add_to_y);
#elif defined(__aarch64__) || defined(SERCE_ARMV7_NEON)
    serce_linear_q_neon(l, x, T, y, bias, add_to_y);
#elif SERCE_ARMV6_SMLAD
    serce_linear_q_armv6(l, x, T, y, bias, add_to_y);
#else
    serce_linear_q_scalar(l, x, T, y, bias, add_to_y);
#endif
}

#endif

/* A small Fourier transform of any length, quick for products of small primes (Serce's are 600 and 1200). Like FFTW's, neither
 * direction is scaled. */
#include "fftw3.h"
#include <math.h>
#include <stdlib.h>

struct fm_fft {
    int n;
    float *w; /* e^(-2 pi i k / n) */
};

void *fftwf_malloc(size_t n) { return _aligned_malloc(n, 64); }
void fftwf_free(void *p) { _aligned_free(p); }

static fftwf_plan plan(int n) {
    fftwf_plan p = malloc(sizeof *p);
    if (!p) return NULL;
    p->n = n;
    p->w = malloc(sizeof(float) * 2 * n);
    if (!p->w) return free(p), NULL;
    for (int k = 0; k < n; k++) {
        const double a = -2 * 3.14159265358979323846 * k / n;
        p->w[2 * k] = (float)cos(a);
        p->w[2 * k + 1] = (float)sin(a);
    }
    return p;
}
fftwf_plan fftwf_plan_dft_r2c_1d(int n, float *in, fftwf_complex *out, unsigned f) { return (void)in, (void)out, (void)f, plan(n); }
fftwf_plan fftwf_plan_dft_c2r_1d(int n, fftwf_complex *in, float *out, unsigned f) { return (void)in, (void)out, (void)f, plan(n); }
void fftwf_destroy_plan(fftwf_plan p) {
    if (p) free(p->w), free(p);
}

/* out[0..n) = the transform of x[0], x[step], ...; n * step is the whole length. */
static void go(const fftwf_plan p, int n, int step, const fftwf_complex *x, fftwf_complex *out) {
    if (n == 1) {
        out[0][0] = x[0][0], out[0][1] = x[0][1];
        return;
    }
    int r = 2;
    while (n % r) r++;
    const int m = n / r;
    for (int j = 0; j < r; j++) go(p, m, step * r, x + j * step, out + j * m);
    fftwf_complex t[r]; /* r is the smallest prime of n */
    for (int k = 0; k < m; k++) {
        for (int j = 0; j < r; j++) {
            const float *w = p->w + 2 * (size_t)(j * k * step), *y = out[j * m + k];
            t[j][0] = y[0] * w[0] - y[1] * w[1];
            t[j][1] = y[0] * w[1] + y[1] * w[0];
        }
        if (r == 2) {
            out[k][0] = t[0][0] + t[1][0], out[k][1] = t[0][1] + t[1][1];
            out[k + m][0] = t[0][0] - t[1][0], out[k + m][1] = t[0][1] - t[1][1];
            continue;
        }
        for (int q = 0; q < r; q++) {
            float re = t[0][0], im = t[0][1];
            for (int j = 1; j < r; j++) {
                const float *w = p->w + 2 * (size_t)(j * q % r * (p->n / r));
                re += t[j][0] * w[0] - t[j][1] * w[1];
                im += t[j][0] * w[1] + t[j][1] * w[0];
            }
            out[q * m + k][0] = re, out[q * m + k][1] = im;
        }
    }
}

void fftwf_execute_dft_r2c(const fftwf_plan p, float *in, fftwf_complex *out) {
    const int n = p->n;
    fftwf_complex x[n], y[n];
    for (int i = 0; i < n; i++) x[i][0] = in[i], x[i][1] = 0;
    go(p, n, 1, x, y);
    for (int k = 0; k <= n / 2; k++) out[k][0] = y[k][0], out[k][1] = y[k][1];
}

void fftwf_execute_dft_c2r(const fftwf_plan p, fftwf_complex *in, float *out) {
    const int n = p->n;
    fftwf_complex x[n], y[n];
    /* backwards is forwards on the conjugate, and the result is real */
    for (int k = 0; k <= n / 2; k++) x[k][0] = in[k][0], x[k][1] = -in[k][1];
    for (int k = n / 2 + 1; k < n; k++) x[k][0] = in[n - k][0], x[k][1] = in[n - k][1];
    go(p, n, 1, x, y);
    for (int i = 0; i < n; i++) out[i] = y[i][0];
}

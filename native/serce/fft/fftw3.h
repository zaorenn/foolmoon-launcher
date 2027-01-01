/* The seven calls of FFTW that Serce makes, done by fft.c: FFTW itself is under the GPL. */
#ifndef FM_FFT_H
#define FM_FFT_H
#include <stddef.h>
typedef float fftwf_complex[2];
typedef struct fm_fft *fftwf_plan;
#define FFTW_ESTIMATE 0U
fftwf_plan fftwf_plan_dft_r2c_1d(int n, float *in, fftwf_complex *out, unsigned flags);
fftwf_plan fftwf_plan_dft_c2r_1d(int n, fftwf_complex *in, float *out, unsigned flags);
void fftwf_execute_dft_r2c(const fftwf_plan p, float *in, fftwf_complex *out);
void fftwf_execute_dft_c2r(const fftwf_plan p, fftwf_complex *in, float *out);
void fftwf_destroy_plan(fftwf_plan p);
void *fftwf_malloc(size_t n);
void fftwf_free(void *p);
#endif

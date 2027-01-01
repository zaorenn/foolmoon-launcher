#include "engine.h"

#include <dirent.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* ---------------------------------------------------------------- voices */

float *serce_voice_load(const char *path, int *n_ref) {
    enum { SPK = SERCE_SPK_DIM, MAX = SPK + 2048 * SERCE_REF_DIM };
    FILE *f = fopen(path, "rb");
    if (!f) return NULL;
    float *v = malloc(MAX * sizeof *v + 1);
    const size_t got = v ? fread(v, 1, MAX * sizeof *v + 1, f) : 0, n = got / sizeof *v;
    fclose(f);
    double ss = 0.0;
    int ok = got % sizeof *v == 0 && n >= SPK && n <= MAX && (n - SPK) % SERCE_REF_DIM == 0;
    for (size_t i = 0; ok && i < n; i++) {
        ok = isfinite(v[i]);
        if (i < SPK) ss += (double)v[i] * v[i];
    }
    if (!ok || ss < 1e-16) return free(v), NULL;
    for (int i = 0; i < SPK; i++) v[i] = (float)(v[i] / sqrt(ss));
    *n_ref = (int)((n - SPK) / SERCE_REF_DIM);
    float *fit = realloc(v, n * sizeof *v);
    return fit ? fit : v;
}

static int cmp_voice(const void *a, const void *b) { return strcmp(((const serce_voice *)a)->name, ((const serce_voice *)b)->name); }

/* Adds dir/<name>.bin|.f32 files to e->voices (a "default" file replaces the built-in default). */
static int scan_voices(serce_engine *e, const char *dir, char *err, size_t errlen) {
    DIR *d = opendir(dir);
    if (!d) return snprintf(err, errlen, "cannot open voices directory %s", dir), -1;
    struct dirent *ent;
    size_t first = e->n_voices;
    while ((ent = readdir(d))) {
        const char *dot = strrchr(ent->d_name, '.');
        const size_t stem = dot ? (size_t)(dot - ent->d_name) : 0;
        if (!dot || stem == 0 || (strcmp(dot, ".bin") && strcmp(dot, ".f32"))) continue;
        if (stem >= sizeof e->voices->name || serce_utf8_count(ent->d_name, strlen(ent->d_name)) < 0) {
            fprintf(stderr, "skipping voice file %s: name too long or not UTF-8\n", ent->d_name);
            continue;
        }
        char path[4352];
        int n_ref = 0;
        snprintf(path, sizeof path, "%s/%s", dir, ent->d_name);
        float *emb = serce_voice_load(path, &n_ref);
        if (!emb) {
            fprintf(stderr, "skipping voice %s: not a voice file (256 finite float32 values, not all 0, then rows of 96)\n", path);
            continue;
        }
        serce_voice *slot = NULL;
        for (size_t i = 0; i < e->n_voices; i++)
            if (strlen(e->voices[i].name) == stem && !memcmp(e->voices[i].name, ent->d_name, stem)) slot = &e->voices[i];
        if (!slot) {
            serce_voice *grown = realloc(e->voices, sizeof *grown * (e->n_voices + 1));
            if (!grown) return closedir(d), free(emb), snprintf(err, errlen, "out of memory"), -1;
            e->voices = grown;
            slot = &e->voices[e->n_voices++];
            memcpy(slot->name, ent->d_name, stem);
            slot->name[stem] = 0;
            slot->emb = NULL;
        }
        free(slot->emb);
        slot->emb = emb, slot->n_ref = n_ref; /* same stem as .bin and .f32: the later one wins */
    }
    closedir(d);
    qsort(e->voices + first, e->n_voices - first, sizeof *e->voices, cmp_voice);
    return 0;
}

serce_engine *serce_engine_open(const char *weights, const char *voices_dir, char *err, size_t errlen) {
    serce_engine *e = calloc(1, sizeof *e);
    char dir[3840], vdir[3904];
    const char *slash = strrchr(weights, '/');
    snprintf(dir, sizeof dir, "%.*s", slash ? (int)(slash - weights) : 1, slash ? weights : ".");
    if (!e || !(e->voices = calloc(1, sizeof *e->voices))) goto fail_oom;
    if (!(e->model = serce_load(weights, err, errlen))) goto fail;
    snprintf(vdir, sizeof vdir, "%s/voices", dir);
    const char *scan_dir = voices_dir ? voices_dir : vdir;
    e->n_voices = 1;
    strcpy(e->voices[0].name, "default");
    int has_vdir = 0;
    DIR *vd = opendir(scan_dir);
    if (vd) {
        closedir(vd);
        has_vdir = 1;
    } else if (voices_dir) {
        snprintf(err, errlen, "cannot open voices directory %s", voices_dir);
        goto fail;
    }
    if (has_vdir && scan_voices(e, scan_dir, err, errlen)) goto fail;
    /* Priority for default voice: voices/default.bin -> ref_speaker.bin -> voices/woman-1.bin -> first voice found. */
    if (!e->voices[0].emb) {
        const char *fallbacks[2];
        char p1[3968], p2[3968];
        snprintf(p1, sizeof p1, "%s/ref_speaker.bin", dir);
        snprintf(p2, sizeof p2, "%s/woman-1.bin", scan_dir);
        fallbacks[0] = p1;
        fallbacks[1] = p2;
        for (int i = 0; i < 2 && !e->voices[0].emb; i++)
            e->voices[0].emb = serce_voice_load(fallbacks[i], &e->voices[0].n_ref);
    }
    if (!e->voices[0].emb && e->n_voices > 1) {
        const size_t bytes = (size_t)(SERCE_SPK_DIM + e->voices[1].n_ref * SERCE_REF_DIM) * sizeof(float);
        float *copy = malloc(bytes);
        if (!copy) goto fail_oom;
        memcpy(copy, e->voices[1].emb, bytes);
        e->voices[0].emb = copy;
        e->voices[0].n_ref = e->voices[1].n_ref;
    }
    if (!e->voices[0].emb) {
        snprintf(err, errlen, "cannot find a default voice in %s or %s", dir, scan_dir);
        goto fail;
    }
    return e;
fail_oom:
    snprintf(err, errlen, "out of memory");
fail:
    serce_engine_close(e);
    return NULL;
}

void serce_engine_close(serce_engine *e) {
    if (!e) return;
    serce_free(e->model);
    for (size_t i = 0; i < e->n_voices; i++) free(e->voices[i].emb);
    free(e->voices);
    free(e);
}

const serce_voice *serce_voice_find(const serce_engine *e, const char *name) {
    for (size_t i = 0; i < e->n_voices; i++)
        if (!strcmp(e->voices[i].name, name)) return &e->voices[i];
    return NULL;
}

/* ---------------------------------------------------------------- post-processing */

static float frame_rms(const float *x, size_t frame) {
    double ss = 0.0;
    for (size_t i = 0; i < frame; i++) ss += (double)x[i] * x[i];
    return (float)sqrt(ss / (double)frame + 1e-12);
}

size_t serce_tidy(float *w, size_t n) {
    const size_t frame = SERCE_SR / 100, nf = n / frame;
    if (nf == 0) return n;
    float max = 0.0f;
    for (size_t f = 0; f < nf; f++) max = fmaxf(max, frame_rms(w + f * frame, frame));
    if (!isfinite(max)) return n;
    const float thr = max * 0.01f;
    size_t a0 = nf, a1 = 0, n_act = 0;
    double ss = 0.0;
    for (size_t f = 0; f < nf; f++) {
        const float r = frame_rms(w + f * frame, frame);
        if (r > thr) {
            if (a0 == nf) a0 = f;
            a1 = f;
            n_act++;
            ss += (double)r * r;
        }
    }
    if (n_act == 0) return n;
    const size_t start = a0 >= 3 ? (a0 - 3) * frame : 0, end = (a1 + 4) * frame < n ? (a1 + 4) * frame : n;
    const size_t len = end - start;
    const float gain = (float)(0.1 / sqrt(ss / (double)n_act));
    float peak = 0.0f;
    memmove(w, w + start, sizeof(float) * len);
    for (size_t i = 0; i < len; i++) {
        w[i] *= gain;
        peak = fmaxf(peak, fabsf(w[i]));
    }
    if (peak > 0.95f) {
        const float s = (float)(0.95 / peak);
        for (size_t i = 0; i < len; i++) w[i] *= s;
    }
    const size_t fade = SERCE_SR / 200 < len / 2 ? SERCE_SR / 200 : len / 2;
    for (size_t i = 0; i < fade; i++) { /* np.linspace(0, 1, fade, dtype=float32) */
        const float r = i == fade - 1 ? 1.0f : (float)((double)i * (1.0 / (double)(fade - 1)));
        w[i] *= r;
        w[len - 1 - i] *= r;
    }
    return len;
}

size_t serce_pause_samples(uint32_t last, double speed) {
    double sec = 0.06;
    switch (last) {
    case '.': case '!': case '?': sec = 0.40; break;
    case ';': case ':': sec = 0.28; break;
    case ',': sec = 0.16; break;
    case '-': sec = 0.12; break;
    }
    return (size_t)(sec * 1.0 / speed * SERCE_SR);
}

void serce_to_s16(const float *x, size_t n, int16_t *out) {
    for (size_t i = 0; i < n; i++) {
        const float v = x[i] * 32767.0f;
        out[i] = isnan(v) ? 0 : (int16_t)(v > 32767.0f ? 32767.0f : v < -32768.0f ? -32768.0f : v);
    }
}

/* ---------------------------------------------------------------- speak loop */

size_t serce_speech_start(serce_speech *s, const serce_model *m, const float *spk, int n_ref, const char *text, double speed,
                          size_t max_chars, uint64_t *rng) {
    memset(s, 0, sizeof *s);
    s->model = m, s->spk = spk, s->n_ref = n_ref, s->speed = speed, s->rng = rng;
    s->n_chunks = serce_split_with_lexicon(text, max_chars, &s->chunks, serce_model_lexicon(m));
    return s->n_chunks;
}

int serce_speech_next(serce_speech *s, float **pcm, size_t *n) {
    *pcm = NULL, *n = 0;
    if (s->next >= s->n_chunks) return 0;
    const serce_text *c = &s->chunks[s->next];
    int *ids = NULL, n_wav = 0;
    float *wav = NULL;
    const size_t n_ids = serce_encode(c->cp, c->len, &ids);
    const int rc = n_ids ? serce_synth(s->model, ids, (int)n_ids, s->spk, s->n_ref, (float)(1.0 / s->speed), s->rng, &wav, &n_wav, NULL) : -1;
    free(ids);
    if (rc) return -1;
    const size_t len = serce_tidy(wav, (size_t)n_wav);
    const size_t pause = s->next + 1 < s->n_chunks ? serce_pause_samples(c->cp[c->len - 1], s->speed) : 0;
    float *out = realloc(wav, sizeof(float) * (len + pause > 0 ? len + pause : 1));
    if (!out) return free(wav), -1;
    memset(out + len, 0, sizeof(float) * pause);
    s->next++;
    s->input_tokens += n_ids;
    s->samples += len + pause;
    *pcm = out, *n = len + pause;
    return 1;
}

void serce_speech_end(serce_speech *s) {
    serce_chunks_free(s->chunks, s->n_chunks);
    s->chunks = NULL, s->n_chunks = 0;
}

/* Turkish text front end, ported from main.py / infer.py: normalize_turkish_text, TurkishTokenizer.encode and
 * split_text. tests/run_tests.c checks it against the Python outputs in tests/golden.json. */
#ifndef SERCE_TEXT_H
#define SERCE_TEXT_H

#include <stddef.h>
#include <stdint.h>

typedef struct {
    uint32_t *cp; /* code points */
    size_t len;
} serce_text;

/* Optional English phones and letter fallback, appended after the original 45 tokens. */
#define SERCE_BILINGUAL_VOCAB 125
typedef struct serce_lexicon serce_lexicon;
struct serce_language;
/* Reads lexicon.tsv next to the weights. The network (language.h) must outlive the lexicon. */
serce_lexicon *serce_lexicon_load(const char *weights_path, const struct serce_language *language, char *err, size_t errlen);
void serce_lexicon_free(serce_lexicon *lex);
size_t serce_split_with_lexicon(const char *utf8, size_t max_chars, serce_text **chunks, const serce_lexicon *lex);

/* Raw UTF-8 -> normalized chunks of about max_chars at most (sentences, then clauses, then balanced word groups).
 * Returns the chunk count; *chunks is malloc'd (serce_chunks_free). Invalid UTF-8 decodes to U+FFFD. */
size_t serce_split(const char *utf8, size_t max_chars, serce_text **chunks);
void serce_chunks_free(serce_text *chunks, size_t n);

/* Token ids for text (normalized again, as TurkishTokenizer.encode does): <bos>, one id per character, <eos>.
 * Returns the count; *ids is malloc'd. */
size_t serce_encode(const uint32_t *cp, size_t len, int **ids);

/* Helpers, also used by the tests; all returned strings are malloc'd UTF-8. */
char *serce_normalize(const char *utf8);
char *serce_utf8(const uint32_t *cp, size_t len);
size_t serce_decode(const char *utf8, uint32_t **cp); /* code point count, (size_t)-1 if out of memory; *cp malloc'd */
long serce_utf8_count(const char *s, size_t len); /* code points in s[0..len), -1 if not valid UTF-8 (or contains NUL) */
char *serce_number_words(const char *digits); /* main.py's _int_to_turkish on a string of ASCII digits */

int serce_token_language(int token); /* Turkish letter 0, English letter or phone 1, any other token -1 */
int serce_word_boundary(int left, int space, int right);

#endif

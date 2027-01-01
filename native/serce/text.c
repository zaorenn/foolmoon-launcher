/* Turkish text front end (see text.h). The Python regexes are hand-coded; each rule reproduces its regex's matching
 * (leftmost, non-overlapping, with backtracking where it can matter). Known, accepted divergences from Python: digits
 * are ASCII only (Python's \d also verbalizes e.g. Arabic-Indic digits), and "letter" / "word character" use compact
 * Unicode approximations (exact for Latin, Greek and Cyrillic text, emoji, punctuation and symbols). */
#include "text.h"
#include "language.h"
#include "latin_fold.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    uint32_t *v;
    size_t n, cap;
} vec;

static int vec_push(vec *a, uint32_t c) {
    if (a->n == a->cap) {
        size_t cap = a->cap ? a->cap * 2 : 64;
        uint32_t *v = realloc(a->v, cap * sizeof *v);
        if (!v) return -1;
        a->v = v, a->cap = cap;
    }
    a->v[a->n++] = c;
    return 0;
}

static size_t utf8_decode(const unsigned char *s, size_t len, size_t *i) {
    unsigned char c = s[*i];
    int extra = c < 0x80 ? 0 : (c >> 5) == 6 ? 1 : (c >> 4) == 14 ? 2 : (c >> 3) == 30 ? 3 : -1;
    uint32_t cp = extra == 0 ? c : extra == 1 ? c & 0x1F : extra == 2 ? c & 0x0F : c & 0x07;
    if (extra < 0 || *i + extra >= len + (extra == 0)) {
        (*i)++;
        return 0xFFFD;
    }
    for (int k = 1; k <= extra; k++) {
        if ((s[*i + k] & 0xC0) != 0x80) {
            (*i)++;
            return 0xFFFD;
        }
        cp = (cp << 6) | (s[*i + k] & 0x3F);
    }
    static const uint32_t min_cp[4] = {0, 0x80, 0x800, 0x10000};
    *i += extra + 1;
    return cp < min_cp[extra] || cp > 0x10FFFF || (cp >= 0xD800 && cp < 0xE000) ? 0xFFFD : cp;
}

static int vec_push_utf8(vec *a, const char *s) {
    size_t len = strlen(s);
    for (size_t i = 0; i < len;)
        if (vec_push(a, (uint32_t)utf8_decode((const unsigned char *)s, len, &i))) return -1;
    return 0;
}

static int append_range(vec *dst, const uint32_t *src, size_t n) {
    for (size_t i = 0; i < n; i++)
        if (vec_push(dst, src[i])) return -1;
    return 0;
}

size_t serce_decode(const char *utf8, uint32_t **cp) {
    vec a = {0};
    if (vec_push_utf8(&a, utf8)) return free(a.v), *cp = NULL, (size_t)-1;
    *cp = a.v;
    return a.n;
}

long serce_utf8_count(const char *s, size_t len) {
    if (memchr(s, 0, len)) return -1;
    size_t n = 0;
    for (size_t i = 0; i < len; n++) {
        const size_t at = i;
        if (utf8_decode((const unsigned char *)s, len, &i) == 0xFFFD &&
            !(i - at == 3 && !memcmp(s + at, "\xEF\xBF\xBD", 3))) /* a literal U+FFFD is fine */
            return -1;
    }
    return (long)n;
}

char *serce_utf8(const uint32_t *cp, size_t len) {
    char *out = malloc(len * 4 + 1), *p = out;
    if (!out) return NULL;
    for (size_t i = 0; i < len; i++) {
        uint32_t c = cp[i];
        if (c < 0x80) *p++ = (char)c;
        else if (c < 0x800) *p++ = (char)(0xC0 | c >> 6), *p++ = (char)(0x80 | (c & 0x3F));
        else if (c < 0x10000) *p++ = (char)(0xE0 | c >> 12), *p++ = (char)(0x80 | ((c >> 6) & 0x3F)), *p++ = (char)(0x80 | (c & 0x3F));
        else *p++ = (char)(0xF0 | c >> 18), *p++ = (char)(0x80 | ((c >> 12) & 0x3F)), *p++ = (char)(0x80 | ((c >> 6) & 0x3F)), *p++ = (char)(0x80 | (c & 0x3F));
    }
    *p = 0;
    return out;
}

/* ---------------------------------------------------------------- character classes (Python semantics) */

static int is_digit(uint32_t c) { return c >= '0' && c <= '9'; }

static int is_space(uint32_t c) { /* str.isspace */
    return (c >= 9 && c <= 13) || (c >= 0x1C && c <= 0x20) || c == 0x85 || c == 0xA0 || c == 0x1680 ||
           (c >= 0x2000 && c <= 0x200A) || c == 0x2028 || c == 0x2029 || c == 0x202F || c == 0x205F || c == 0x3000;
}

static int in_ranges(const uint32_t (*r)[2], size_t n, uint32_t c) { /* r sorted, inclusive */
    size_t lo = 0, hi = n;
    while (lo < hi) {
        size_t mid = (lo + hi) / 2;
        if (c < r[mid][0]) hi = mid;
        else if (c > r[mid][1]) lo = mid + 1;
        else return 1;
    }
    return 0;
}

static int is_letter(uint32_t c) { /* str.isalpha */
    if (c < 0x80) return (c | 32) >= 'a' && (c | 32) <= 'z';
    return in_ranges(ALPHA_RANGES, sizeof ALPHA_RANGES / sizeof *ALPHA_RANGES, c);
}

static int is_word(uint32_t c) { /* \w: str.isalnum() or '_' */
    if (c < 0x80) return is_digit(c) || c == '_' || ((c | 32) >= 'a' && (c | 32) <= 'z');
    return in_ranges(ALNUM_RANGES, sizeof ALNUM_RANGES / sizeof *ALNUM_RANGES, c);
}

static uint32_t to_lower(uint32_t c) { /* str.lower for Latin, Greek, Cyrillic: all that can reach the vocabulary */
    if (c >= 'A' && c <= 'Z') return c + 32;
    if (c < 0xC0) return c;
    if (c <= 0xDE) return c == 0xD7 ? c : c + 32;
    if (c >= 0x100 && c <= 0x137) return c & 1 ? c : c + 1;
    if (c >= 0x139 && c <= 0x148) return c & 1 ? c + 1 : c;
    if (c >= 0x14A && c <= 0x177) return c & 1 ? c : c + 1;
    if (c == 0x178) return 0xFF;
    if (c >= 0x179 && c <= 0x17E) return c & 1 ? c + 1 : c;
    if (c >= 0x391 && c <= 0x3AB && c != 0x3A2) return c + 32;
    if (c >= 0x410 && c <= 0x42F) return c + 32;
    if (c >= 0x400 && c <= 0x40F) return c + 80;
    if (c == 0x212A) return 'k'; /* KELVIN SIGN */
    return c;
}

/* ---------------------------------------------------------------- numbers */

static const char *ONES[10] = {"", "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz"};
static const char *TENS[10] = {"", "on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan"};
static const char *SCALES[6] = {"", "bin", "milyon", "milyar", "trilyon", "katrilyon"};
static const char *MONTHS[13] = {
    "", "ocak", "şubat", "mart", "nisan", "mayıs", "haziran",
    "temmuz", "ağustos", "eylül", "ekim", "kasım", "aralık",
};
static const struct { const char *k, *v; } ABBREVS[] = {
    {"dr", "doktor"}, {"prof", "profesör"}, {"doç", "doçent"}, {"av", "avukat"},
    {"vb", "ve benzeri"}, {"vs", "vesaire"}, {"örn", "örneğin"}, {"bkz", "bakınız"},
    {"yy", "yüzyıl"}, {"dk", "dakika"}, {"sk", "sokak"}, {"cad", "cadde"},
    {"mah", "mahalle"}, {"apt", "apartman"}, {"no", "numara"}, {"tel", "telefon"},
};
static const char *ORDINAL_HEADS[] = {
    "dünya", "sokak", "cadde", "mahalle", "bulvar", "meclis", "cumhuriyet",
    "lig", "yüzyıl", "kat", "madde", "bölüm", "sınıf", "sezon", "tur",
    "cilt", "savaş", "savaşı", "ülke", "bölge", "derece", "sıra", "kısım",
    "dönem", "çağ",
};
static const struct { uint32_t ch; const char *name; } TR_LETTERS[] = {
    {'a', "a"}, {'b', "be"}, {'c', "ce"}, {0xE7, "çe"}, {'d', "de"}, {'e', "e"}, {'f', "fe"}, {'g', "ge"},
    {0x11F, "yumuşak ge"}, {'h', "he"}, {0x131, "ı"}, {'i', "i"}, {'j', "je"}, {'k', "ke"}, {'l', "le"}, {'m', "me"},
    {'n', "ne"}, {'o', "o"}, {0xF6, "ö"}, {'p', "pe"}, {'r', "re"}, {'s', "se"}, {0x15F, "şe"}, {'t', "te"},
    {'u', "u"}, {0xFC, "ü"}, {'v', "ve"}, {'y', "ye"}, {'z', "ze"}, {'q', "kü"}, {'w', "ve"}, {'x', "iks"},
};
static const char *VALID_TR_CODAS[] = {
    "lk", "lp", "lt", "lç", "ls", "rk", "rp", "rt", "rç", "rs", "rf", "rn",
    "rm", "nk", "nt", "nç", "ns", "mp", "st", "şt", "ft", "kt", "pt", "yt",
};
static const struct { const char *k, *v; } BASE_UNITS[] = {
    {"m", "metre"}, {"g", "gram"}, {"l", "litre"}, {"lt", "litre"}, {"s", "saniye"}, {"sn", "saniye"},
    {"sa", "saat"}, {"saat", "saat"}, {"dk", "dakika"}, {"hz", "hertz"}, {"b", "bayt"}, {"bit", "bit"},
    {"mil", "mil"}, {"w", "vat"}, {"wh", "vatsaat"}, {"v", "volt"}, {"a", "amper"},
};
static const struct { uint32_t pfx; const char *name; const char *allowed[10]; } SI_PREFIXES[] = {
    {'t', "tera", {"b", "bit", "hz", "w", "wh", NULL}},
    {'g', "giga", {"b", "bit", "hz", "w", "wh", NULL}},
    {'m', "mega", {"b", "bit", "hz", "w", "wh", "v", NULL}},
    {'m', "mili", {"m", "g", "l", "s", "sn", NULL}},
    {'k', "kilo", {"m", "g", "l", "hz", "b", "bit", "w", "wh", "v", NULL}},
    {'c', "santi", {"m", "l", NULL}},
    {'d', "desi", {"m", "l", NULL}},
    {0xB5, "mikro", {"m", "g", "l", "s", NULL}},
    {0x3BC, "mikro", {"m", "g", "l", "s", NULL}},
};

static uint32_t tr_lower_cp(uint32_t c) { return c == 0x130 ? 'i' : c == 'I' ? 0x131 : to_lower(c); }

static int is_tr_vowel(uint32_t c) {
    return c == 'a' || c == 'e' || c == 0x131 || c == 'i' || c == 'o' || c == 0xF6 || c == 'u' || c == 0xFC;
}

static int is_tr_alpha(uint32_t c, int allow_circ) {
    if ((c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z')) return 1;
    switch (c) {
    case 0xC7: case 0xE7: case 0x11E: case 0x11F: case 0x130: case 0x131:
    case 0xD6: case 0xF6: case 0x15E: case 0x15F: case 0xDC: case 0xFC:
        return 1;
    case 0xC2: case 0xE2: case 0xCE: case 0xEE: case 0xDB: case 0xFB:
        return allow_circ;
    }
    return 0;
}

static int is_lower_tr(uint32_t c) {
    return (c >= 'a' && c <= 'z') || c == 0xE7 || c == 0x11F || c == 0x131 ||
           c == 0xF6 || c == 0x15F || c == 0xFC || c == 0xE2 || c == 0xEE || c == 0xFB;
}

static int is_tr_slash_alnum(uint32_t c) {
    return is_digit(c) || (c >= 'a' && c <= 'z') || c == 0xE7 || c == 0x11F || c == 0x131 ||
           c == 0xF6 || c == 0x15F || c == 0xFC;
}

static int is_invisible_strip(uint32_t c) {
    return c == 0x200B || c == 0x200C || c == 0x200D || c == 0xFEFF || c == 0x00AD;
}

static uint32_t lookup2(const uint32_t (*t)[2], size_t n, uint32_t key) { /* t sorted by [0]; 0 if absent */
    size_t lo = 0, hi = n;
    while (lo < hi) {
        size_t mid = (lo + hi) / 2;
        if (t[mid][0] == key) return t[mid][1];
        if (t[mid][0] < key) lo = mid + 1;
        else hi = mid;
    }
    return 0;
}

static uint32_t fold_diacritic(uint32_t c) {
    if (c >= 0x00C0 && c - 0x00C0 < sizeof LATIN_FOLD) return LATIN_FOLD[c - 0x00C0] ? LATIN_FOLD[c - 0x00C0] : c;
    uint32_t f = c >= 0x80 ? lookup2(FOLD_EXTRA, sizeof FOLD_EXTRA / sizeof *FOLD_EXTRA, c) : 0;
    return f ? f : c;
}

static int ccc_of(uint32_t c) { /* canonical combining class */
    size_t lo = 0, hi = c < 0x300 ? 0 : sizeof CCC_RANGES / sizeof *CCC_RANGES;
    while (lo < hi) {
        size_t mid = (lo + hi) / 2;
        if (c < CCC_RANGES[mid][0]) hi = mid;
        else if (c > CCC_RANGES[mid][1]) lo = mid + 1;
        else return (int)CCC_RANGES[mid][2];
    }
    return 0;
}

static int push_decomposed(vec *v, uint32_t c) { /* full canonical decomposition */
    size_t lo = 0, hi = c < 0xC0 ? 0 : sizeof DECOMP / sizeof *DECOMP;
    while (lo < hi) {
        size_t mid = (lo + hi) / 2;
        if (DECOMP[mid][0] == c)
            return push_decomposed(v, DECOMP[mid][1]) || (DECOMP[mid][2] && push_decomposed(v, DECOMP[mid][2])) ? -1 : 0;
        if (DECOMP[mid][0] < c) lo = mid + 1;
        else hi = mid;
    }
    return vec_push(v, c);
}

static uint32_t nfc_compose(uint32_t base, uint32_t mark) { /* canonical composition of a pair; 0 if none */
    size_t lo = 0, hi = sizeof NFC_PAIRS / sizeof *NFC_PAIRS;
    while (lo < hi) {
        size_t mid = (lo + hi) / 2;
        const uint32_t *e = NFC_PAIRS[mid];
        if (e[0] == base && e[1] == mark) return e[2];
        if (e[0] < base || (e[0] == base && e[1] < mark)) lo = mid + 1;
        else hi = mid;
    }
    return 0;
}

static uint32_t abbrev_key(const uint32_t *cp, size_t n, uint32_t *key, size_t cap) { /* as Pass F and K will read it */
    size_t k = 0;
    for (size_t i = 0; i < n; i++) {
        uint32_t c = fold_diacritic(tr_lower_cp(cp[i]));
        if (k + 2 > cap) return 0;
        if (c == 'x') key[k++] = 'k', key[k++] = 's';
        else key[k++] = c == 'w' ? 'v' : c == 'q' ? 'k' : c;
    }
    return (uint32_t)k;
}

static int is_abbrev_letter(uint32_t c) { return is_word(c) && !is_digit(c) && c != '_'; } /* [^\W\d_] */

static int is_tr_upper_strict(uint32_t c) {
    return (c >= 'A' && c <= 'Z') ||
           c == 0xC7 || c == 0x11E || c == 0x130 || c == 0xD6 || c == 0x15E || c == 0xDC;
}

static int is_unit_base_char(uint32_t c) {
    return is_tr_slash_alnum(c) && !is_digit(c) ? 1 : c == 0xB5 || c == 0x3BC;
}

static int is_unit_char(uint32_t c) { return is_unit_base_char(c) || c == 0xB2 || c == 0xB3; }

static int cp_eq_ascii(const uint32_t *cp, size_t n, const char *s) {
    size_t slen = strlen(s);
    if (n != slen) return 0;
    for (size_t i = 0; i < n; i++)
        if (cp[i] != (unsigned char)s[i]) return 0;
    return 1;
}

static int eq_utf8_exact(const uint32_t *cp, size_t n, const char *s) {
    size_t slen = strlen(s), j = 0;
    for (size_t i = 0; i < n; i++) {
        if (j >= slen) return 0;
        if (cp[i] != (uint32_t)utf8_decode((const unsigned char *)s, slen, &j)) return 0;
    }
    return j == slen;
}

static int roman_val(uint32_t c) {
    switch (c) {
    case 'I': return 1; case 'V': return 5; case 'X': return 10;
    case 'L': return 50; case 'C': return 100; case 'D': return 500; case 'M': return 1000;
    }
    return 0;
}

static int roman_to_int(const uint32_t *cp, size_t n) {
    if (n == 0) return 0;
    int total = 0;
    for (size_t i = 0; i < n; i++) {
        int v = roman_val(cp[i]);
        if (!v) return 0;
        int nxt = i + 1 < n ? roman_val(cp[i + 1]) : 0;
        total += v < nxt ? -v : v;
    }
    if (total < 1 || total > 399) return 0;
    static const struct { int v; const char *s; } T[9] = {
        {100, "C"}, {90, "XC"}, {50, "L"}, {40, "XL"}, {10, "X"}, {9, "IX"}, {5, "V"}, {4, "IV"}, {1, "I"},
    };
    char buf[16] = "";
    int rem = total;
    for (int k = 0; k < 9; k++) {
        while (rem >= T[k].v) {
            if (strlen(buf) + strlen(T[k].s) >= sizeof buf) return 0;
            strcat(buf, T[k].s);
            rem -= T[k].v;
        }
    }
    return cp_eq_ascii(cp, n, buf) ? total : 0;
}

static int push_spelled_turkish(vec *out, const uint32_t *cp, size_t n) {
    int first = 1;
    for (size_t i = 0; i < n; i++) {
        if (cp[i] == '.') continue;
        uint32_t lo = tr_lower_cp(cp[i]);
        for (size_t k = 0; k < sizeof TR_LETTERS / sizeof *TR_LETTERS; k++) {
            if (TR_LETTERS[k].ch == lo) {
                if ((!first && vec_push(out, ' ')) || vec_push_utf8(out, TR_LETTERS[k].name)) return -1;
                first = 0;
                break;
            }
        }
    }
    return 0;
}

static int is_shouting(const vec *s) {
    size_t total = 0, upper = 0;
    for (size_t i = 0; i < s->n;) {
        if (!is_tr_alpha(s->v[i], 0)) { i++; continue; }
        size_t j = i;
        int all_up = 1;
        while (j < s->n && is_tr_alpha(s->v[j], 0)) {
            if (!is_tr_upper_strict(s->v[j]) || s->v[j] == 'Q' || s->v[j] == 'W' || s->v[j] == 'X') all_up = 0;
            j++;
        }
        if (j - i >= 2) {
            total++;
            if (all_up) upper++;
        }
        i = j;
    }
    return total > 0 && upper * 2 > total;
}

static int is_phonotactic_initialism(const uint32_t *cp, size_t n) {
    uint32_t lo[8];
    if (n < 2 || n > 6) return 0;
    int vowels = 0, cons = 0;
    for (size_t i = 0; i < n; i++) {
        lo[i] = tr_lower_cp(cp[i]);
        if (is_tr_vowel(lo[i])) {
            vowels++;
            cons = 0;
        } else if (++cons >= 3) {
            return 1;
        }
    }
    if (vowels == 0) return 1;
    if (!is_tr_vowel(lo[n - 1]) && !is_tr_vowel(lo[n - 2])) {
        for (size_t k = 0; k < sizeof VALID_TR_CODAS / sizeof *VALID_TR_CODAS; k++)
            if (eq_utf8_exact(lo + n - 2, 2, VALID_TR_CODAS[k])) return 0;
        return 1;
    }
    return 0;
}

static const char *find_base_unit(const uint32_t *cp, size_t n) {
    for (size_t i = 0; i < sizeof BASE_UNITS / sizeof *BASE_UNITS; i++)
        if (cp_eq_ascii(cp, n, BASE_UNITS[i].k)) return BASE_UNITS[i].v;
    return NULL;
}

static int is_single_letter_unit(uint32_t c) {
    return c == 'm' || c == 'g' || c == 'l' || c == 's' || c == 'b' || c == 'v' || c == 'a'; /* w is always a unit */
}

static int parse_single_unit(const uint32_t *cp, size_t n, int attached, int in_rate, char *out, size_t out_cap) {
    const char *power = "";
    if (n > 0 && cp[n - 1] == 0xB2) power = "kare", n--;
    else if (n > 0 && cp[n - 1] == 0xB3) power = "küp", n--;
    const char *base_name = find_base_unit(cp, n);
    if (base_name) {
        if (*power && !(n == 1 && cp[0] == 'm')) return 0;
        if (!*power && !in_rate && !attached && n == 1 && is_single_letter_unit(cp[0])) return 0;
        return snprintf(out, out_cap, "%s%s", base_name, power) < (int)out_cap;
    }
    for (size_t i = 0; i < sizeof SI_PREFIXES / sizeof *SI_PREFIXES; i++) {
        if (n >= 2 && cp[0] == SI_PREFIXES[i].pfx) {
            for (int k = 0; SI_PREFIXES[i].allowed[k]; k++) {
                if (cp_eq_ascii(cp + 1, n - 1, SI_PREFIXES[i].allowed[k])) {
                    if (*power && !(n - 1 == 1 && cp[1] == 'm')) return 0;
                    base_name = find_base_unit(cp + 1, n - 1);
                    return base_name && snprintf(out, out_cap, "%s%s%s", SI_PREFIXES[i].name, base_name, power) < (int)out_cap;
                }
            }
        }
    }
    return 0;
}

static int parse_unit_expr(const uint32_t *cp, size_t n, int attached, char *out, size_t out_cap) {
    if (n >= 3 && cp_eq_ascii(cp + n - 3, 3, "bps")) {
        const char *pfx = NULL;
        if (n == 3) pfx = "bit";
        else if (n == 4) {
            uint32_t c = cp[0];
            pfx = c == 'k' ? "kilobit" : c == 'm' ? "megabit" : c == 'g' ? "gigabit" : c == 't' ? "terabit" : NULL;
        }
        return pfx && snprintf(out, out_cap, "%s bölü saniye", pfx) < (int)out_cap;
    }
    for (size_t i = 0; i < n; i++) {
        if (cp[i] == '/') {
            if (i == 0 || i + 1 == n) return 0;
            for (size_t k = i + 1; k < n; k++)
                if (cp[k] == '/') return 0;
            char u1[64], u2[64];
            if (!parse_single_unit(cp, i, 1, 1, u1, sizeof u1)) return 0;
            if (i == 2 && cp[0] == 'k' && cp[1] == 'm' && n - i - 1 == 1 && cp[i + 1] == 's') {
                strcpy(u2, "saat");
            } else if (!parse_single_unit(cp + i + 1, n - i - 1, 1, 1, u2, sizeof u2)) {
                return 0;
            }
            return snprintf(out, out_cap, "%s bölü %s", u1, u2) < (int)out_cap;
        }
    }
    return parse_single_unit(cp, n, attached, 0, out, out_cap);
}

static int eq_utf8_tr_lower(const uint32_t *cp, size_t n, const char *s) {
    size_t slen = strlen(s), j = 0;
    for (size_t i = 0; i < n; i++) {
        if (j >= slen) return 0;
        if (tr_lower_cp(cp[i]) != (uint32_t)utf8_decode((const unsigned char *)s, slen, &j)) return 0;
    }
    return j == slen;
}

static size_t match_utf8_at(const vec *s, size_t i, const char *lit) {
    size_t l = strlen(lit), j = 0, k = i;
    while (j < l) {
        if (k >= s->n) return 0;
        if (s->v[k++] != (uint32_t)utf8_decode((const unsigned char *)lit, l, &j)) return 0;
    }
    return k - i;
}

/* digits: ASCII digit code points. Appends the number in words (digit-by-digit if > 18 digits). */
static int push_number(vec *out, const uint32_t *d, size_t n) {
    while (n > 0 && *d == '0') d++, n--;
    if (n == 0) return vec_push_utf8(out, "sıfır");
    if (n > 18) {
        for (size_t i = 0; i < n; i++) {
            const char *w = d[i] == '0' ? "sıfır" : ONES[d[i] - '0'];
            if ((i > 0 && vec_push(out, ' ')) || vec_push_utf8(out, w)) return -1;
        }
        return 0;
    }
    unsigned long long v = 0;
    for (size_t i = 0; i < n; i++) v = v * 10 + (d[i] - '0');
    char parts[6][64];
    int np = 0;
    for (int scale = 0; scale < 6 && v > 0; scale++) {
        int g = (int)(v % 1000);
        v /= 1000;
        if (g == 0) continue;
        char words[64] = "";
        int h = g / 100, t = g / 10 % 10, o = g % 10;
        if (h) strcat(strcat(words, h == 1 ? "" : ONES[h]), h == 1 ? "yüz" : " yüz");
        if (t) strcat(strcat(words, *words ? " " : ""), TENS[t]);
        if (o) strcat(strcat(words, *words ? " " : ""), ONES[o]);
        if (scale == 1 && g == 1) strcpy(parts[np++], "bin");
        else if (scale > 0) strcat(strcat(strcpy(parts[np++], words), " "), SCALES[scale]);
        else strcpy(parts[np++], words);
    }
    for (int i = np - 1; i >= 0; i--)
        if ((i < np - 1 && vec_push(out, ' ')) || vec_push_utf8(out, parts[i])) return -1;
    return 0;
}

static int push_int_val(vec *out, int val) {
    uint32_t d[16];
    size_t n = 0;
    if (val == 0) d[n++] = '0';
    else {
        uint32_t rev[16];
        size_t rn = 0;
        while (val > 0) rev[rn++] = (uint32_t)('0' + val % 10), val /= 10;
        while (rn > 0) d[n++] = rev[--rn];
    }
    return push_number(out, d, n);
}

static int push_frac(vec *out, const uint32_t *d, size_t n) {
    size_t z = 0;
    while (z < n && d[z] == '0') z++;
    if (z == n) return vec_push_utf8(out, "sıfır");
    for (size_t i = 0; i < z; i++)
        if (vec_push_utf8(out, "sıfır ")) return -1;
    return push_number(out, d + z, n - z);
}

static int push_num_words(vec *out, int neg, const uint32_t *id, size_t in_n, const uint32_t *fd, size_t fn) {
    if (neg && vec_push_utf8(out, "eksi ")) return -1;
    if (push_number(out, id, in_n)) return -1;
    if (fd && (vec_push_utf8(out, " virgül ") || push_frac(out, fd, fn))) return -1;
    return 0;
}

static int push_ordinal(vec *out, const uint32_t *d, size_t n) {
    vec w = {0};
    int rc = -1;
    if (push_number(&w, d, n)) goto done;
    if (w.n >= 4 && w.v[w.n - 4] == 'd' && w.v[w.n - 3] == 0xF6 && w.v[w.n - 2] == 'r' && w.v[w.n - 1] == 't') {
        for (size_t i = 0; i < w.n - 1; i++)
            if (vec_push(out, w.v[i])) goto done;
        rc = vec_push_utf8(out, "düncü");
        goto done;
    }
    uint32_t last_v = 'i';
    for (size_t i = w.n; i > 0; i--)
        if (is_tr_vowel(w.v[i - 1])) { last_v = w.v[i - 1]; break; }
    uint32_t v = (last_v == 'a' || last_v == 0x131) ? 0x131
               : (last_v == 'e' || last_v == 'i') ? 'i'
               : (last_v == 'o' || last_v == 'u') ? 'u' : 0xFC;
    for (size_t i = 0; i < w.n; i++)
        if (vec_push(out, w.v[i])) goto done;
    if (!is_tr_vowel(w.v[w.n - 1]) && vec_push(out, v)) goto done;
    if (vec_push(out, 'n') || vec_push(out, 'c') || vec_push(out, v)) goto done;
    rc = 0;
done:
    free(w.v);
    return rc;
}

static int parse_ascii_int(const uint32_t *d, size_t n) {
    int v = 0;
    for (size_t i = 0; i < n; i++) v = v * 10 + (int)(d[i] - '0');
    return v;
}

static int is_ord_vowel(uint32_t c) {
    return c == 'i' || c == 0x131 || c == 'u' || c == 0xFC || c == 0x130 || c == 'I' || c == 'U' || c == 0xDC;
}

static int is_ord_suffix(const uint32_t *cp, size_t n) {
    static const char *const SUFS[8] = {"inci", "ıncı", "uncu", "üncü", "nci", "ncı", "ncu", "ncü"};
    for (size_t i = 0; i < 8; i++)
        if (eq_utf8_tr_lower(cp, n, SUFS[i])) return 1;
    return 0;
}

static int is_ordinal_head(const uint32_t *cp, size_t n) {
    for (size_t i = 0; i < sizeof ORDINAL_HEADS / sizeof *ORDINAL_HEADS; i++)
        if (eq_utf8_tr_lower(cp, n, ORDINAL_HEADS[i])) return 1;
    return 0;
}

static const char *abbrev_lookup(const uint32_t *cp, size_t n) {
    uint32_t key[32];
    size_t k = abbrev_key(cp, n, key, sizeof key / sizeof *key);
    for (size_t i = 0; k && i < sizeof ABBREVS / sizeof *ABBREVS; i++)
        if (eq_utf8_exact(key, k, ABBREVS[i].k)) return ABBREVS[i].v;
    return NULL;
}

static size_t digit_run(const vec *s, size_t i) {
    while (i < s->n && is_digit(s->v[i])) i++;
    return i;
}

static int match_opt_num(const vec *s, size_t start, int *neg, size_t *is, size_t *ie, size_t *fs, size_t *fe, size_t *end,
                         int require_not_word) {
    size_t p = start;
    *neg = 0;
    if (p < s->n && s->v[p] == '-') *neg = 1, p++;
    if (p >= s->n || !is_digit(s->v[p])) return 0;
    size_t j = digit_run(s, p);
    *is = p, *ie = j, *fs = *fe = 0, *end = j;
    if (j + 1 < s->n && (s->v[j] == ',' || s->v[j] == '.') && is_digit(s->v[j + 1])) {
        size_t k = digit_run(s, j + 1);
        *fs = j + 1, *fe = k, *end = k;
    }
    if (require_not_word && *end < s->n && is_word(s->v[*end])) {
        if (*fe > 0) {
            *fs = *fe = 0, *end = j;
            if (*end < s->n && is_word(s->v[*end])) return 0;
        } else {
            return 0;
        }
    }
    return 1;
}

static int match_pos_num(const vec *s, size_t start, size_t *end, int nonzero_or_dec) {
    if (start >= s->n || !is_digit(s->v[start])) return 0;
    size_t j = digit_run(s, start), e = j;
    int has_dec = 0;
    if (j + 1 < s->n && (s->v[j] == ',' || s->v[j] == '.') && is_digit(s->v[j + 1])) {
        e = digit_run(s, j + 1);
        has_dec = 1;
    }
    if (nonzero_or_dec && s->v[start] == '0' && !(has_dec && j - start == 1)) return 0;
    *end = e;
    return 1;
}

char *serce_number_words(const char *digits) {
    vec d = {0}, out = {0};
    char *s = NULL;
    if (vec_push_utf8(&d, digits) == 0 && push_number(&out, d.v, d.n) == 0) s = serce_utf8(out.v, out.n);
    free(d.v), free(out.v);
    return s;
}

/* ---------------------------------------------------------------- normalize_turkish_text */

static int nfc(const uint32_t *in, size_t len, vec *out) { /* unicodedata.normalize("NFC"), Hangul aside */
    for (size_t i = 0; i < len; i++)
        if (push_decomposed(out, in[i])) return -1;
    for (size_t i = 1; i < out->n; i++) { /* canonical order: stable sort of each run of marks by class */
        uint32_t c = out->v[i];
        int cc = ccc_of(c);
        size_t j = i;
        for (; cc && j > 0 && ccc_of(out->v[j - 1]) > cc; j--) out->v[j] = out->v[j - 1];
        out->v[j] = c;
    }
    if (!out->n) return 0;
    size_t starter = 0, w = 1; /* compose (UAX #15): a mark joins the last starter unless blocked */
    int last = ccc_of(out->v[0]) ? 256 : 0;
    for (size_t r = 1; r < out->n; r++) {
        uint32_t c = out->v[r], comp = nfc_compose(out->v[starter], c);
        int cc = ccc_of(c);
        if (comp && (last < cc || last == 0)) {
            out->v[starter] = comp;
            continue;
        }
        if (cc == 0) starter = w;
        last = cc;
        out->v[w++] = c;
    }
    out->n = w;
    return 0;
}

static int normalize_vec(const uint32_t *in, size_t len, vec *out) {
    vec a = {0}, b = {0};
    int rc = -1;
    /* Pass A: NFC, fold stray i+dot, strip invisibles, quotes/dashes/ellipsis */
    if (nfc(in, len, &b)) goto done;
    for (size_t i = 0; i < b.n; i++) {
        uint32_t c = b.v[i];
        if (c == 'i' && i + 1 < b.n && b.v[i + 1] == 0x0307) i++;
        if (is_invisible_strip(c)) continue;
        if (c == 0x2026) {
            if (vec_push_utf8(&a, "...")) goto done;
            continue;
        }
        c = c == 0x2019 || c == 0x2018 ? '\'' : c == 0x201C || c == 0x201D ? '"'
          : (c >= 0x2010 && c <= 0x2015) || c == 0x2212 || c == 0xFE58 || c == 0xFE63 || c == 0xFF0D ? '-'
          : c; /* hyphens, dashes, minus signs */
        if (vec_push(&a, c)) goto done;
    }
    /* Pass B0.1: era M.Ö./MÖ -> milattan önce */
    b.n = 0;
    for (size_t i = 0; i < a.n;) {
        if ((i == 0 || !is_word(a.v[i - 1])) && a.v[i] == 'M') {
            size_t p = i + 1;
            if (p < a.n && a.v[p] == '.') p++;
            if (p < a.n && a.v[p] == 0xD6) {
                p++;
                if (p < a.n && a.v[p] == '.' && (p + 1 == a.n || !is_word(a.v[p + 1]))) p++; /* M.Ö.500: dot stays */
                if (p == a.n || !is_word(a.v[p])) {
                    if (vec_push_utf8(&b, "milattan önce")) goto done;
                    i = p;
                    continue;
                }
            }
        }
        if (vec_push(&b, a.v[i++])) goto done;
    }
    /* Pass B0.2: era M.S. and year-preceding MS -> milattan sonra */
    a.n = 0;
    for (size_t i = 0; i < b.n;) {
        if (i == 0 || !is_word(b.v[i - 1])) {
            size_t mlen = match_utf8_at(&b, i, "M.S.");
            if (mlen && (i + mlen == b.n || !is_word(b.v[i + mlen]))) {
                if (vec_push_utf8(&a, "milattan sonra")) goto done;
                i += mlen;
                continue;
            }
            if (i + 2 < b.n && b.v[i] == 'M' && b.v[i + 1] == 'S' && is_space(b.v[i + 2])) {
                size_t p = i + 2;
                while (p < b.n && is_space(b.v[p])) p++;
                if (p < b.n && is_digit(b.v[p])) {
                    if (vec_push_utf8(&a, "milattan sonra")) goto done;
                    i += 2;
                    continue;
                }
            }
        }
        if (vec_push(&a, b.v[i++])) goto done;
    }
    /* Pass B0.3: dotted initialisms */
    b.n = 0;
    for (size_t i = 0; i < a.n;) {
        if (i == 0 || !is_word(a.v[i - 1])) {
            size_t p = i, pairs = 0;
            while (pairs < 6 && p + 1 < a.n && is_tr_upper_strict(a.v[p]) && a.v[p + 1] == '.') {
                p += 2;
                pairs++;
            }
            if (pairs >= 2 && (p == a.n || !is_word(a.v[p]))) {
                if (push_spelled_turkish(&b, a.v + i, p - i)) goto done;
                i = p;
                continue;
            }
        }
        if (vec_push(&b, a.v[i++])) goto done;
    }
    /* Pass B0.4: phonotactic ALL-CAPS letter speller (skip shouting lines & Roman ordinals); then back into b */
    int shouting = is_shouting(&b);
    a.n = 0;
    for (size_t i = 0; i < b.n;) {
        if (!shouting && is_tr_upper_strict(b.v[i]) && (i == 0 || !is_word(b.v[i - 1]))) {
            size_t j = i;
            while (j < b.n && is_tr_upper_strict(b.v[j])) j++;
            size_t wlen = j - i;
            if (wlen >= 2 && wlen <= 6 && (j == b.n || !is_word(b.v[j])) &&
                !(j < b.n && b.v[j] == '.' && roman_to_int(b.v + i, wlen) > 0) &&
                is_phonotactic_initialism(b.v + i, wlen)) {
                if (push_spelled_turkish(&a, b.v + i, wlen)) goto done;
                i = j;
                continue;
            }
        }
        if (vec_push(&a, b.v[i++])) goto done;
    }
    {
        vec t = a;
        a = b, b = t;
    }
    /* Pass B: unambiguous Turkish abbreviations */
    a.n = 0;
    for (size_t i = 0; i < b.n;) {
        if (is_abbrev_letter(b.v[i]) && (i == 0 || !is_word(b.v[i - 1]))) {
            size_t j = i;
            while (j < b.n && is_abbrev_letter(b.v[j])) j++;
            if (j < b.n && b.v[j] == '.' && (j + 1 == b.n || !is_word(b.v[j + 1]))) {
                const char *exp = abbrev_lookup(b.v + i, j - i);
                if (exp) {
                    if (vec_push_utf8(&a, exp)) goto done;
                    i = j + 1;
                    continue;
                }
            }
        }
        if (vec_push(&a, b.v[i++])) goto done;
    }
    /* Pass C1: dates DD.MM.YYYY / DD/MM/YYYY */
    b.n = 0;
    for (size_t i = 0; i < a.n;) {
        if (is_digit(a.v[i]) && (i == 0 || (!is_word(a.v[i - 1]) && a.v[i - 1] != '.' && a.v[i - 1] != '/'))) {
            size_t d_end = digit_run(&a, i);
            if ((d_end - i == 1 || d_end - i == 2) && d_end < a.n && (a.v[d_end] == '.' || a.v[d_end] == '/')) {
                uint32_t sep = a.v[d_end];
                size_t m_s = d_end + 1, m_e = digit_run(&a, m_s);
                if ((m_e - m_s == 1 || m_e - m_s == 2) && m_e < a.n && a.v[m_e] == sep) {
                    size_t y_s = m_e + 1, y_e = digit_run(&a, y_s);
                    if (y_e - y_s == 4 && (y_e == a.n || !is_word(a.v[y_e]))) {
                        int d = parse_ascii_int(a.v + i, d_end - i);
                        int mo = parse_ascii_int(a.v + m_s, m_e - m_s);
                        int y = parse_ascii_int(a.v + y_s, 4);
                        if (d >= 1 && d <= 31 && mo >= 1 && mo <= 12 && y >= 1000 && y <= 2999) {
                            if (push_int_val(&b, d) || vec_push(&b, ' ') || vec_push_utf8(&b, MONTHS[mo]) ||
                                vec_push(&b, ' ') || push_int_val(&b, y))
                                goto done;
                            i = y_e;
                            continue;
                        }
                    }
                }
            }
        }
        if (vec_push(&b, a.v[i++])) goto done;
    }
    /* Pass C2: clock times HH:MM */
    a.n = 0;
    for (size_t i = 0; i < b.n;) {
        if (is_digit(b.v[i]) && (i == 0 || (!is_word(b.v[i - 1]) && b.v[i - 1] != ':'))) {
            size_t h_e = digit_run(&b, i);
            if ((h_e - i == 1 || h_e - i == 2) && h_e < b.n && b.v[h_e] == ':') {
                size_t mn_s = h_e + 1, mn_e = digit_run(&b, mn_s);
                if (mn_e - mn_s == 2 && (mn_e == b.n || (!is_word(b.v[mn_e]) && b.v[mn_e] != ':'))) {
                    int h = parse_ascii_int(b.v + i, h_e - i);
                    int mn = parse_ascii_int(b.v + mn_s, 2);
                    if (h >= 0 && h <= 23 && mn >= 0 && mn <= 59) {
                        if (push_int_val(&a, h)) goto done;
                        if (mn > 0 && mn < 10 && (vec_push_utf8(&a, " sıfır ") || push_int_val(&a, mn))) goto done;
                        if (mn >= 10 && (vec_push(&a, ' ') || push_int_val(&a, mn))) goto done;
                        i = mn_e;
                        continue;
                    }
                }
            }
        }
        if (vec_push(&a, b.v[i++])) goto done;
    }
    /* Pass D: (?<=[0-9])\.(?=[0-9]{3}(?:[^0-9]|$)) -> "": thousands separators */
    b.n = 0;
    for (size_t i = 0; i < a.n; i++) {
        if (a.v[i] == '.' && i > 0 && is_digit(a.v[i - 1]) && i + 3 < a.n && is_digit(a.v[i + 1]) && is_digit(a.v[i + 2]) &&
            is_digit(a.v[i + 3]) && (i + 4 == a.n || !is_digit(a.v[i + 4])))
            continue;
        if (vec_push(&b, a.v[i])) goto done;
    }
    /* Pass E1: explicit ordinal suffixes (e.g. 4'üncü, 4'üncüsü, 2'nci) */
    a.n = 0;
    for (size_t i = 0; i < b.n;) {
        if (is_digit(b.v[i]) && (i == 0 || (!is_word(b.v[i - 1]) && b.v[i - 1] != '.' && b.v[i - 1] != ','))) {
            size_t j = digit_run(&b, i), s = j;
            if (s < b.n && b.v[s] == '\'') s++;
            size_t slen = 0;
            if (s + 4 <= b.n && is_ord_vowel(b.v[s]) && (b.v[s + 1] == 'n' || b.v[s + 1] == 'N') &&
                (b.v[s + 2] == 'c' || b.v[s + 2] == 'C') && is_ord_vowel(b.v[s + 3]) && is_ord_suffix(b.v + s, 4))
                slen = 4;
            else if (s + 3 <= b.n && (b.v[s] == 'n' || b.v[s] == 'N') && (b.v[s + 1] == 'c' || b.v[s + 1] == 'C') &&
                     is_ord_vowel(b.v[s + 2]) && is_ord_suffix(b.v + s, 3))
                slen = 3;
            if (slen) {
                if (push_ordinal(&a, b.v + i, j - i)) goto done;
                i = s + slen;
                continue;
            }
        }
        if (vec_push(&a, b.v[i++])) goto done;
    }
    /* Pass E2: dotted ordinals (case of following word still intact) */
    b.n = 0;
    for (size_t i = 0; i < a.n;) {
        if (is_digit(a.v[i]) && (i == 0 || (!is_word(a.v[i - 1]) && a.v[i - 1] != '.' && a.v[i - 1] != ','))) {
            size_t j = digit_run(&a, i);
            if (j < a.n && a.v[j] == '.') {
                size_t sp = j + 1;
                while (sp < a.n && is_space(a.v[sp])) sp++;
                if (sp > j + 1 && sp < a.n && is_tr_alpha(a.v[sp], 1)) {
                    size_t we = sp;
                    while (we < a.n && is_tr_alpha(a.v[we], 1)) we++;
                    if (is_lower_tr(a.v[sp]) || is_ordinal_head(a.v + sp, we - sp)) {
                        if (push_ordinal(&b, a.v + i, j - i)) goto done;
                        for (size_t k = j + 1; k < we; k++)
                            if (vec_push(&b, a.v[k])) goto done;
                        i = we;
                        continue;
                    }
                }
            }
        }
        if (vec_push(&b, a.v[i++])) goto done;
    }
    /* Pass E3: Roman numeral dotted ordinals I.-CCCXCIX. (algorithmic, case preserved) */
    a.n = 0;
    for (size_t i = 0; i < b.n;) {
        if ((i == 0 || !is_word(b.v[i - 1])) && roman_val(b.v[i])) {
            size_t j = i;
            while (j < b.n && roman_val(b.v[j])) j++;
            int val = (j < b.n && b.v[j] == '.') ? roman_to_int(b.v + i, j - i) : 0;
            if (val > 0) {
                size_t sp = j + 1;
                while (sp < b.n && is_space(b.v[sp])) sp++;
                if (sp > j + 1 && sp < b.n && is_tr_alpha(b.v[sp], 1)) {
                    size_t we = sp;
                    while (we < b.n && is_tr_alpha(b.v[we], 1)) we++;
                    if (j - i >= 2 || is_lower_tr(b.v[sp]) || is_ordinal_head(b.v + sp, we - sp)) {
                        char ds[16];
                        uint32_t dv[16];
                        size_t dn = (size_t)snprintf(ds, sizeof ds, "%d", val);
                        for (size_t q = 0; q < dn; q++) dv[q] = (uint32_t)ds[q];
                        if (push_ordinal(&a, dv, dn)) goto done;
                        for (size_t k = j + 1; k < we; k++)
                            if (vec_push(&a, b.v[k])) goto done;
                        i = we;
                        continue;
                    }
                }
            }
        }
        if (vec_push(&a, b.v[i++])) goto done;
    }
    /* Pass F: Turkish lowercasing + foreign Latin diacritic folding (keep ç, ğ, ı, ö, ş, ü, w, q, x intact) */
    for (size_t i = 0; i < a.n; i++) a.v[i] = fold_diacritic(tr_lower_cp(a.v[i]));
    /* Pass G1: prefix % */
    b.n = 0;
    for (size_t i = 0; i < a.n;) {
        int minus = a.v[i] == '-' && i + 1 < a.n && a.v[i + 1] == '%' && (i == 0 || !is_word(a.v[i - 1]));
        if (minus || a.v[i] == '%') {
            size_t p = i + 1 + minus;
            while (p < a.n && is_space(a.v[p])) p++;
            int neg;
            size_t is, ie, fs, fe, end;
            if (match_opt_num(&a, p, &neg, &is, &ie, &fs, &fe, &end, 1)) {
                if ((minus && vec_push_utf8(&b, "eksi ")) || vec_push_utf8(&b, "yüzde ") ||
                    push_num_words(&b, neg, a.v + is, ie - is, fe ? a.v + fs : NULL, fe - fs))
                    goto done;
                i = end;
                continue;
            }
        }
        if (vec_push(&b, a.v[i++])) goto done;
    }
    /* Pass G2: suffix % */
    a.n = 0;
    for (size_t i = 0; i < b.n;) {
        if (i == 0 || !is_word(b.v[i - 1])) {
            int neg;
            size_t is, ie, fs, fe, end;
            if (match_opt_num(&b, i, &neg, &is, &ie, &fs, &fe, &end, 0)) {
                size_t p = end;
                while (p < b.n && is_space(b.v[p])) p++;
                if (p < b.n && b.v[p] == '%') {
                    if (vec_push_utf8(&a, "yüzde ") || push_num_words(&a, neg, b.v + is, ie - is, fe ? b.v + fs : NULL, fe - fs))
                        goto done;
                    i = p + 1;
                    continue;
                }
            }
        }
        if (vec_push(&a, b.v[i++])) goto done;
    }
    /* Pass G3: prefix currency */
    b.n = 0;
    for (size_t i = 0; i < a.n;) {
        int minus = a.v[i] == '-' && i + 1 < a.n && (i == 0 || !is_word(a.v[i - 1]));
        uint32_t c = a.v[i + minus];
        const char *curr = c == 0x20BA ? "lira" : c == 0x20AC ? "avro" : c == '$' ? "dolar" : c == 0xA3 ? "sterlin" : c == 0xA5 ? "yen" : NULL;
        if (curr) {
            size_t p = i + 1 + minus;
            while (p < a.n && is_space(a.v[p])) p++;
            int neg;
            size_t is, ie, fs, fe, end;
            if (match_opt_num(&a, p, &neg, &is, &ie, &fs, &fe, &end, 1)) {
                if (push_num_words(&b, neg || minus, a.v + is, ie - is, fe ? a.v + fs : NULL, fe - fs) || vec_push(&b, ' ') ||
                    vec_push_utf8(&b, curr))
                    goto done;
                i = end;
                continue;
            }
        }
        if (vec_push(&b, a.v[i++])) goto done;
    }
    /* Pass G4: temperature */
    a.n = 0;
    for (size_t i = 0; i < b.n;) {
        if (i == 0 || !is_word(b.v[i - 1])) {
            int neg;
            size_t is, ie, fs, fe, end;
            if (match_opt_num(&b, i, &neg, &is, &ie, &fs, &fe, &end, 0)) {
                size_t p = end;
                while (p < b.n && is_space(b.v[p])) p++;
                if (p < b.n && b.v[p] == 0xB0) {
                    size_t q = p + 1;
                    while (q < b.n && is_space(b.v[q])) q++;
                    if (q < b.n && (b.v[q] == 'c' || b.v[q] == 'f') && (q + 1 == b.n || !is_word(b.v[q + 1]))) {
                        if (push_num_words(&a, neg, b.v + is, ie - is, fe ? b.v + fs : NULL, fe - fs) ||
                            vec_push_utf8(&a, b.v[q] == 'c' ? " derece" : " fahrenhayt"))
                            goto done;
                        i = q + 1;
                        continue;
                    }
                }
            }
        }
        if (vec_push(&a, b.v[i++])) goto done;
    }
    /* Pass G5: standalone symbols */
    b.n = 0;
    for (size_t i = 0; i < a.n; i++) {
        uint32_t c = a.v[i];
        const char *word = c == 0x20BA ? " lira " : c == 0x20AC ? " avro " : c == '$' ? " dolar " : c == 0xA3 ? " sterlin "
                         : c == 0xA5 ? " yen " : c == 0xB0 ? " derece " : c == '&' ? " ve " : c == '+' ? " artı "
                         : c == '=' ? " eşittir " : c == '@' ? " et " : NULL;
        if (word ? vec_push_utf8(&b, word) : vec_push(&b, c)) goto done;
    }
    /* Pass H1: compositional rate units (before slash-between-letters and single units) */
    a.n = 0;
    for (size_t i = 0; i < b.n;) {
        if (i == 0 || !is_word(b.v[i - 1])) {
            int neg;
            size_t is, ie, fs, fe, end;
            if (match_opt_num(&b, i, &neg, &is, &ie, &fs, &fe, &end, 0)) {
                size_t p = end;
                while (p < b.n && is_space(b.v[p])) p++;
                size_t q = p;
                while (q < b.n && is_unit_char(b.v[q])) q++;
                size_t u_end = 0;
                if (q > p && q < b.n && b.v[q] == '/') {
                    size_t r = q + 1;
                    while (r < b.n && is_unit_char(b.v[r])) r++;
                    if (r > q + 1) u_end = r;
                } else if ((q - p == 3 || q - p == 4) && cp_eq_ascii(b.v + q - 3, 3, "bps")) {
                    if (q - p == 3 || b.v[p] == 't' || b.v[p] == 'g' || b.v[p] == 'm' || b.v[p] == 'k') u_end = q;
                }
                char spoken[128];
                if (u_end && (u_end == b.n || !is_word(b.v[u_end])) &&
                    parse_unit_expr(b.v + p, u_end - p, 1, spoken, sizeof spoken)) {
                    if (push_num_words(&a, neg, b.v + is, ie - is, fe ? b.v + fs : NULL, fe - fs) ||
                        vec_push(&a, ' ') || vec_push_utf8(&a, spoken))
                        goto done;
                    i = u_end;
                    continue;
                }
            }
        }
        if (vec_push(&a, b.v[i++])) goto done;
    }
    /* Pass H1.5a: simple numeric fractions A/B (before slash-to-space) */
    b.n = 0;
    for (size_t i = 0; i < a.n;) {
        if (is_digit(a.v[i]) && (i == 0 || (!is_word(a.v[i - 1]) && a.v[i - 1] != '/' && a.v[i - 1] != '.' && a.v[i - 1] != ','))) {
            size_t ae = digit_run(&a, i);
            if (ae < a.n && a.v[ae] == '/' && ae + 1 < a.n && is_digit(a.v[ae + 1])) {
                size_t be = digit_run(&a, ae + 1);
                if (be == a.n || (!is_word(a.v[be]) && a.v[be] != '/' && a.v[be] != '.' && a.v[be] != ',')) {
                    if (push_number(&b, a.v + i, ae - i) || vec_push_utf8(&b, " bölü ") ||
                        push_number(&b, a.v + ae + 1, be - (ae + 1)))
                        goto done;
                    i = be;
                    continue;
                }
            }
        }
        if (vec_push(&b, a.v[i++])) goto done;
    }
    /* Pass H1.5b: slash between Turkish/ASCII lowercase letters or digits -> space */
    a.n = 0;
    for (size_t i = 0; i < b.n; i++) {
        uint32_t c = b.v[i];
        if (c == '/' && i > 0 && i + 1 < b.n && is_tr_slash_alnum(b.v[i - 1]) &&
            (is_tr_slash_alnum(b.v[i + 1]) || (b.v[i + 1] == '-' && i + 2 < b.n && is_tr_slash_alnum(b.v[i + 2]))))
            c = ' ';
        if (vec_push(&a, c)) goto done;
    }
    /* Pass H2: NxM dimensions, repeated for chains like 2x2x2 (digits stay numeric so Pass H3/I/J handle units and
       decimals; the second number ends at its last digit, so a unit may follow) */
    for (int changed = 1; changed;) {
        changed = 0;
        b.n = 0;
        for (size_t i = 0; i < a.n;) {
            if (i == 0 || !is_word(a.v[i - 1])) {
                size_t le, re;
                if (match_pos_num(&a, i, &le, 1)) {
                    size_t p = le;
                    while (p < a.n && is_space(a.v[p])) p++;
                    if (p < a.n && (a.v[p] == 'x' || a.v[p] == 0xD7)) {
                        size_t q = p + 1;
                        while (q < a.n && is_space(a.v[q])) q++;
                        if (match_pos_num(&a, q, &re, 0)) {
                            if (append_range(&b, a.v + i, le - i) || vec_push_utf8(&b, " çarpı ") ||
                                append_range(&b, a.v + q, re - q))
                                goto done;
                            i = re;
                            changed = 1;
                            continue;
                        }
                    }
                }
            }
            if (vec_push(&b, a.v[i++])) goto done;
        }
        if (changed) {
            vec t = a;
            a = b, b = t;
        }
    }
    /* Pass H2b: Nx -> N kat (3x daha hızlı); then back into b for Pass H3 */
    a.n = 0;
    for (size_t i = 0; i < b.n;) {
        if (is_digit(b.v[i]) && (i == 0 || !is_word(b.v[i - 1]))) {
            size_t e = digit_run(&b, i);
            if (e + 1 < b.n && (b.v[e] == ',' || b.v[e] == '.') && is_digit(b.v[e + 1])) e = digit_run(&b, e + 1);
            if (e < b.n && (b.v[e] == 'x' || b.v[e] == 0xD7) && (e + 1 == b.n || !is_word(b.v[e + 1]))) {
                if (append_range(&a, b.v + i, e - i) || vec_push_utf8(&a, " kat")) goto done;
                i = e + 1;
                continue;
            }
        }
        if (vec_push(&a, b.v[i++])) goto done;
    }
    {
        vec t = a;
        a = b, b = t;
    }
    /* Pass H3: compositional single/powered units */
    a.n = 0;
    for (size_t i = 0; i < b.n;) {
        if (i == 0 || !is_word(b.v[i - 1])) {
            int neg;
            size_t is, ie, fs, fe, end;
            if (match_opt_num(&b, i, &neg, &is, &ie, &fs, &fe, &end, 0)) {
                size_t p = end;
                int has_sp = 0;
                if (p < b.n && is_space(b.v[p])) has_sp = 1, p++;
                size_t q = p;
                while (q < b.n && is_unit_base_char(b.v[q])) q++;
                if (q > p) {
                    if (q < b.n && (b.v[q] == 0xB2 || b.v[q] == 0xB3)) q++;
                    char spoken[128];
                    if ((q == b.n || !is_word(b.v[q])) &&
                        parse_unit_expr(b.v + p, q - p, !has_sp, spoken, sizeof spoken)) {
                        if (push_num_words(&a, neg, b.v + is, ie - is, fe ? b.v + fs : NULL, fe - fs) ||
                            vec_push(&a, ' ') || vec_push_utf8(&a, spoken))
                            goto done;
                        i = q;
                        continue;
                    }
                }
            }
        }
        if (vec_push(&a, b.v[i++])) goto done;
    }
    /* Pass I: decimals */
    b.n = 0;
    for (size_t i = 0; i < a.n;) {
        if (i == 0 || !is_word(a.v[i - 1])) {
            int neg;
            size_t is, ie, fs, fe, end;
            if (match_opt_num(&a, i, &neg, &is, &ie, &fs, &fe, &end, 1) && fe > 0) {
                if (push_num_words(&b, neg, a.v + is, ie - is, a.v + fs, fe - fs)) goto done;
                i = end;
                continue;
            }
        }
        if (vec_push(&b, a.v[i++])) goto done;
    }
    /* Pass J: cardinals */
    a.n = 0;
    for (size_t i = 0; i < b.n;) {
        if (i == 0 || !is_word(b.v[i - 1])) {
            int neg;
            size_t is, ie, fs, fe, end;
            if (match_opt_num(&b, i, &neg, &is, &ie, &fs, &fe, &end, 1) && fe == 0) {
                if (push_num_words(&a, neg, b.v + is, ie - is, NULL, 0)) goto done;
                i = end;
                continue;
            }
        }
        if (vec_push(&a, b.v[i++])) goto done;
    }
    /* Pass K: a lone q w x by its name, else w q x -> v k ks (Turkish reading; after units and NxM used them),
       \s+ -> " ", strip */
    for (size_t i = 0; i < a.n; i++) {
        uint32_t c = a.v[i];
        if (!is_space(c)) {
            int lone = (c == 'q' || c == 'w' || c == 'x') && (i == 0 || !is_word(a.v[i - 1])) &&
                       (i + 1 == a.n || !is_word(a.v[i + 1]));
            if (lone ? vec_push_utf8(out, c == 'q' ? "kü" : c == 'w' ? "ve" : "iks")
                     : c == 'x' ? vec_push_utf8(out, "ks") : vec_push(out, c == 'w' ? 'v' : c == 'q' ? 'k' : c))
                goto done;
        } else if (out->n && out->v[out->n - 1] != ' ' && i + 1 < a.n) {
            if (vec_push(out, ' ')) goto done;
        }
    }
    while (out->n && out->v[out->n - 1] == ' ') out->n--;
    rc = 0;
done:
    free(a.v), free(b.v);
    return rc;
}

char *serce_normalize(const char *utf8) {
    vec in = {0}, out = {0};
    char *s = NULL;
    if (vec_push_utf8(&in, utf8) == 0 && normalize_vec(in.v, in.n, &out) == 0) s = serce_utf8(out.v, out.n);
    free(in.v), free(out.v);
    return s;
}

/* ---------------------------------------------------------------- optional bilingual vocabulary (bilingual.py) */

enum { PHONE_START = 0xE000, N_PHONES = 54, LETTER_START = PHONE_START + N_PHONES };

static int is_english_token(uint32_t c) { return c >= PHONE_START && c < LETTER_START + 26; }

/* Sorted, read-only entries backed by a single allocation. No locale-dependent case conversion. */
struct serce_lexicon {
    char *data;
    char **words;
    size_t n;
    const struct serce_language *language;
};

void serce_lexicon_free(serce_lexicon *lex) {
    if (!lex) return;
    free(lex->data);
    free(lex->words);
    free(lex);
}

serce_lexicon *serce_lexicon_load(const char *weights, const struct serce_language *language, char *err, size_t errlen) {
    const char *slash = strrchr(weights, '/');
    size_t prefix = slash ? (size_t)(slash - weights) + 1 : 0;
    char *path = malloc(prefix + sizeof "lexicon.tsv");
    if (!path) return snprintf(err, errlen, "out of memory"), NULL;
    memcpy(path, weights, prefix);
    strcpy(path + prefix, "lexicon.tsv");
    FILE *f = fopen(path, "rb");
    free(path);
    if (!f) return snprintf(err, errlen, "bilingual weights need lexicon.tsv in the same directory"), NULL;
    serce_lexicon *lex = calloc(1, sizeof *lex);
    long bytes;
    if (!lex || fseek(f, 0, SEEK_END) || (bytes = ftell(f)) <= 0 || bytes > 32 * 1024 * 1024 || fseek(f, 0, SEEK_SET))
        goto fail;
    lex->language = language;
    size_t size = (size_t)bytes;
    lex->data = malloc(size + 1);
    if (!lex->data || fread(lex->data, 1, size, f) != size || memchr(lex->data, 0, size)) goto fail;
    lex->data[size] = 0;
    size_t count = 0;
    for (size_t i = 0; i < size; i++) count += lex->data[i] == '\n';
    if (count == 0 || count > 1000000 || lex->data[size - 1] != '\n') goto fail;
    lex->words = malloc(count * sizeof *lex->words);
    if (!lex->words) goto fail;
    char *line = lex->data;
    while (*line) {
        char *end = strchr(line, '\n');
        if (!end) goto fail;
        *end = 0;
        char *phones = strchr(line, '\t');
        if (!phones || phones == line || !phones[1]) goto fail;
        *phones++ = 0;
        if (strspn(line, "abcdefghijklmnopqrstuvwxyz'") != strlen(line) ||
            (lex->n && strcmp(lex->words[lex->n - 1], line) >= 0)) goto fail;
        for (char *p = phones; *p; p++)
            if (*p < 33 || *p >= 33 + N_PHONES) goto fail;
        lex->words[lex->n++] = line;
        line = end + 1;
    }
    fclose(f);
    return lex;
fail:
    fclose(f);
    serce_lexicon_free(lex);
    snprintf(err, errlen, "invalid or unreadable lexicon.tsv");
    return NULL;
}

static int compare_entry(const void *word, const void *entry) { return strcmp(word, *(char *const *)entry); }

/* The phones of an English word, NULL if unknown */
static const char *lookup_english(const serce_lexicon *lex, const char *word) {
    char **entry = bsearch(word, lex->words, lex->n, sizeof *lex->words, compare_entry);
    return entry ? *entry + strlen(*entry) + 1 : NULL;
}

static int push_phones(vec *out, const char *phones) {
    for (; *phones; phones++)
        if (vec_push(out, PHONE_START + (unsigned)*phones - 33)) return -1;
    return 0;
}

static int number_word(vec *out, const serce_lexicon *lex, const char *word, int ordinal) {
    char form[32];
    if (ordinal) {
        static const char *const irregular[][2] = {{"one","first"}, {"two","second"}, {"three","third"},
            {"five","fifth"}, {"eight","eighth"}, {"nine","ninth"}, {"twelve","twelfth"}};
        size_t n = strlen(word);
        if (word[n - 1] == 'y') snprintf(form, sizeof form, "%.*sieth", (int)n - 1, word);
        else snprintf(form, sizeof form, "%sth", word);
        for (size_t i = 0; i < sizeof irregular / sizeof *irregular; i++)
            if (!strcmp(word, irregular[i][0])) strcpy(form, irregular[i][1]);
        word = form;
    }
    const char *phones = lookup_english(lex, word);
    if (phones) return push_phones(out, phones);
    for (; *word; word++)
        if (vec_push(out, LETTER_START + *word - 'a')) return -1;
    return 0;
}

static int english_integer(vec *out, const serce_lexicon *lex, uint64_t x, int ordinal) {
    static const char *const small[] = {"zero","one","two","three","four","five","six","seven","eight","nine",
        "ten","eleven","twelve","thirteen","fourteen","fifteen","sixteen","seventeen","eighteen","nineteen"};
    static const char *const tens[] = {"","","twenty","thirty","forty","fifty","sixty","seventy","eighty","ninety"};
    if (x < 20) return number_word(out, lex, small[x], ordinal);
    if (x < 100) {
        if (number_word(out, lex, tens[x / 10], ordinal && x % 10 == 0)) return -1;
        return x % 10 && (vec_push(out, ' ') || number_word(out, lex, small[x % 10], ordinal));
    }
    uint64_t scale = x >= 1000000000 ? 1000000000 : x >= 1000000 ? 1000000 : x >= 1000 ? 1000 : 100;
    const char *word = scale == 100 ? "hundred" : scale == 1000 ? "thousand" : scale == 1000000 ? "million" : "billion";
    if (english_integer(out, lex, x / scale, 0) || vec_push(out, ' ') ||
        number_word(out, lex, word, ordinal && x % scale == 0)) return -1;
    return x % scale && (vec_push(out, ' ') || english_integer(out, lex, x % scale, ordinal));
}

static int english_number(vec *out, const serce_lexicon *lex, const uint32_t *s, size_t n) {
    size_t end = n, digits = 0;
    int ordinal = is_letter(s[n - 1]);
    if (ordinal) end -= 2;
    uint64_t value = 0;
    size_t i = 0;
    for (; i < end && s[i] != '.'; i++)
        if (is_digit(s[i]) && ++digits <= 12) value = value * 10 + s[i] - '0';
    if (digits > 12 || (digits > 1 && s[0] == '0')) {
        for (size_t j = 0; j < i; j++)
            if (is_digit(s[j]) && ((j && vec_push(out, ' ')) || english_integer(out, lex, s[j] - '0', 0))) return -1;
    } else if (value >= 1100 && value < 2000 && value % 100 && i == end) {
        if (english_integer(out, lex, value / 100, 0) || vec_push(out, ' ')) return -1;
        if (value % 100 < 10 && (number_word(out, lex, "oh", 0) || vec_push(out, ' '))) return -1;
        if (english_integer(out, lex, value % 100, ordinal)) return -1;
    } else if (english_integer(out, lex, value, ordinal)) return -1;
    if (i < end) {
        if (vec_push(out, ' ') || number_word(out, lex, "point", 0)) return -1;
        for (i++; i < end; i++)
            if (vec_push(out, ' ') || english_integer(out, lex, s[i] - '0', 0)) return -1;
    }
    return 0;
}

static size_t number_end(const uint32_t *s, size_t i, size_t n) {
    while (i < n && is_digit(s[i])) i++;
    while (i + 3 < n && s[i] == ',' && is_digit(s[i+1]) && is_digit(s[i+2]) && is_digit(s[i+3])) i += 4;
    if (i + 1 < n && s[i] == '.' && is_digit(s[i + 1])) {
        i++;
        while (i < n && is_digit(s[i])) i++;
    }
    if (i + 1 < n && ((s[i] == 's' && s[i+1] == 't') || (s[i] == 'n' && s[i+1] == 'd') ||
        (s[i] == 'r' && s[i+1] == 'd') || (s[i] == 't' && s[i+1] == 'h'))) i += 2;
    return i;
}

static uint32_t mark_letter(uint32_t c) {
    static const uint32_t marked[][2] = {{'c', 0xE7}, {'g', 0x11F}, {'i', 0x131}, {'o', 0xF6}, {'s', 0x15F}, {'u', 0xFC},
                                         {'C', 0xC7}, {'G', 0x11E}, {'O', 0xD6}, {'S', 0x15E}, {'U', 0xDC}};
    for (size_t i = 0; i < sizeof marked / sizeof *marked; i++)
        if (c == marked[i][0]) return marked[i][1];
    return c;
}

static uint32_t english_lower(uint32_t c) { return c == 0x130 ? 'i' : to_lower(c); }

/* Where the word s[0..n) stops being English (0: Turkish, n: English). Candidate boundaries come from apostrophes,
 * known English stems, or a clear switch in the scores. key: the lowercase word, for the lexicon. */
static size_t english_end(const serce_lexicon *lex, const uint32_t *s, size_t n, const float (*score)[2], char *key) {
    float sum = 0, best = 0;
    size_t cut = 0;
    const int number = is_digit(s[0]);
    int ascii = 1;
    for (size_t k = 1; k <= n; k++) {
        const uint32_t c = fold_diacritic(english_lower(s[k - 1]));
        if (c != '\'') sum += score[k - 1][0];
        ascii &= c < 128;
        if (ascii) key[k - 1] = (char)c, key[k] = 0;
        /* Permit short or out-of-dictionary stems at a clear English-to-Turkish boundary (bilingual.py). */
        const int clear_switch = k >= 2 && k + 2 <= n && sum / (float)k > 1.5f && score[k - 1][0] > 3.0f && score[k][0] < -1.5f;
        if (sum > best && (k == n || (!number && ((s[k] == '\'' && k >= 2) || clear_switch ||
            (k >= 3 && ascii && lookup_english(lex, key) && sum / (float)k > 0.3f))))) best = sum, cut = k;
    }
    return cut;
}

/* Bilingual text -> English as phones, and Turkish with the letters that were typed without their marks */
static int english_spans(const serce_lexicon *lex, uint32_t *s, size_t n, vec *out) {
    float (*score)[2] = malloc(sizeof *score * (n + 1));
    char *key = malloc(n + 1);
    if (!score || !key) goto fail;
    for (size_t i = 0; i < n; i++)
        if (s[i] == 0x2019 || s[i] == 0x2018) s[i] = '\'';
    if (language_tag(lex->language, s, n, score)) goto fail;
    for (size_t i = 0, end; i < n; i = end) {
        end = i + 1;
        if (!is_letter(s[i]) && !is_digit(s[i])) {
            if (vec_push(out, s[i])) goto fail;
            continue;
        }
        if (is_digit(s[i])) end = number_end(s, i, n);
        else
            while (end < n && (is_letter(s[end]) || (s[end] == '\'' && end + 1 < n && is_letter(s[end + 1])))) end++;
        size_t cut = i + english_end(lex, s + i, end - i, (const float (*)[2])score + i, key);
        if (cut > i && is_digit(s[i])) {
            if (english_number(out, lex, s + i, end - i)) goto fail;
        } else if (cut > i) {
            int ascii = 1;
            for (size_t j = i; j < cut; j++) {
                const uint32_t c = fold_diacritic(english_lower(s[j]));
                ascii &= c < 128;
                if (ascii) key[j - i] = (char)c;
            }
            key[cut - i] = 0;
            const char *phones = ascii ? lookup_english(lex, key) : NULL;
            if (phones && push_phones(out, phones)) goto fail;
            for (size_t j = i; j < cut && !phones; j++) {
                const uint32_t c = fold_diacritic(english_lower(s[j]));
                if (c != '\'' && vec_push(out, c >= 'a' && c <= 'z' ? LETTER_START + c - 'a' : c)) goto fail;
            }
            if (cut < end && s[cut] == '\'') cut++;
        }
        for (size_t j = cut; j < end; j++)
            if (vec_push(out, score[j][1] > 0 ? mark_letter(s[j]) : s[j] == 'I' ? 0x130 : s[j])) goto fail;
    }
    free(score);
    free(key);
    return 0;
fail:
    free(score);
    free(key);
    return -1;
}

/* ---------------------------------------------------------------- tokenizer */

/* Vocabulary after <pad> <bos> <eos> <unk> (ids 0-3), in id order: " abcçdefgğhıijklmnoöprsştuüvyz.,!?;:-'\"()" */
static const uint32_t VOCAB[] = {' ', 'a', 'b', 'c', 0xE7, 'd', 'e', 'f', 'g', 0x11F, 'h', 0x131, 'i', 'j', 'k', 'l', 'm',
                                 'n', 'o', 0xF6, 'p', 'r', 's', 0x15F, 't', 'u', 0xFC, 'v', 'y', 'z', '.', ',', '!', '?',
                                 ';', ':', '-', '\'', '"', '(', ')'};
enum { BOS = 1, EOS = 2, UNK = 3, N_VOCAB = sizeof VOCAB / sizeof *VOCAB };

int serce_token_language(int token) {
    if (token < 4) return -1;
    const int c = token - 4;
    if (c >= N_VOCAB && c < N_VOCAB + N_PHONES + 26) return 1;
    return c < N_VOCAB && is_letter(VOCAB[c]) ? 0 : -1;
}

int serce_word_boundary(int left, int space, int right) {
    return space == 4 && serce_token_language(left) >= 0 && serce_token_language(right) >= 0;
}

size_t serce_encode(const uint32_t *cp, size_t len, int **ids) {
    vec norm = {0};
    *ids = NULL;
    if (normalize_vec(cp, len, &norm) || !(*ids = malloc((norm.n + 2) * sizeof **ids))) {
        free(norm.v);
        return 0;
    }
    size_t n = 0;
    (*ids)[n++] = BOS;
    for (size_t i = 0; i < norm.n; i++) {
        int id = UNK;
        for (int k = 0; k < N_VOCAB; k++)
            if (VOCAB[k] == norm.v[i]) id = k + 4;
        if (is_english_token(norm.v[i])) id = 4 + N_VOCAB + (int)norm.v[i] - PHONE_START;
        (*ids)[n++] = id;
    }
    (*ids)[n++] = EOS;
    free(norm.v);
    return n;
}

/* ---------------------------------------------------------------- split_text */

typedef struct {
    vec *v;
    size_t n, cap;
} vecs;

static int vecs_push(vecs *l, vec item) {
    if (l->n == l->cap) {
        size_t cap = l->cap ? l->cap * 2 : 16;
        vec *v = realloc(l->v, cap * sizeof *v);
        if (!v) return -1;
        l->v = v, l->cap = cap;
    }
    l->v[l->n++] = item;
    return 0;
}

static void vecs_free(vecs *l) {
    for (size_t i = 0; i < l->n; i++) free(l->v[i].v);
    free(l->v);
    *l = (vecs){0};
}

/* re.split(r"(?<=[marks])\s+", s) */
static int split_after(const uint32_t *s, size_t n, const char *marks, vecs *out) {
    vec cur = {0};
    for (size_t i = 0; i < n;) {
        if (is_space(s[i]) && i > 0 && s[i - 1] && s[i - 1] < 0x80 && strchr(marks, (int)s[i - 1])) {
            while (i < n && is_space(s[i])) i++;
            if (vecs_push(out, cur)) return free(cur.v), -1;
            cur = (vec){0};
            continue;
        }
        if (vec_push(&cur, s[i++])) return free(cur.v), -1;
    }
    if (vecs_push(out, cur)) return free(cur.v), -1;
    return 0;
}

/* infer.py's _pack: greedily joins parts with spaces while the result stays within limit. Consumes parts. */
static int pack(vecs *parts, size_t limit, vecs *out) {
    for (size_t i = 0; i < parts->n; i++) {
        vec *last = out->n ? &out->v[out->n - 1] : NULL;
        if (last && last->n + 1 + parts->v[i].n <= limit) {
            if (vec_push(last, ' ') || append_range(last, parts->v[i].v, parts->v[i].n)) return -1;
        } else {
            if (vecs_push(out, parts->v[i])) return -1;
            parts->v[i] = (vec){0};
        }
    }
    return 0;
}

/* infer.py's _balanced: cuts words into `groups` runs of roughly equal character length. */
static int balanced(const vecs *words, size_t groups, vecs *out) {
    size_t total = 0;
    for (size_t i = 0; i < words->n; i++) total += words->v[i].n + (i ? 1 : 0);
    size_t pos = 0, n_out = 0;
    vec cur = {0};
    int has_cur = 0;
    for (size_t i = 0; i < words->n; i++) {
        const vec *w = &words->v[i];
        if (has_cur && (double)pos + (double)w->n / 2.0 > (double)(total * (n_out + 1)) / (double)groups) {
            if (vecs_push(out, cur)) return free(cur.v), -1;
            cur = (vec){0}, has_cur = 0, n_out++;
        }
        if ((has_cur && vec_push(&cur, ' ')) || append_range(&cur, w->v, w->n)) return free(cur.v), -1;
        has_cur = 1;
        pos += w->n + 1;
    }
    if (vecs_push(out, cur)) return free(cur.v), -1;
    return 0;
}

static int has_letter(const vec *s) {
    for (size_t i = 0; i < s->n; i++)
        if (is_letter(s->v[i]) || is_english_token(s->v[i])) return 1;
    return 0;
}

static int is_line_break(uint32_t c) { /* str.splitlines boundaries */
    return c == '\n' || c == '\r' || c == 0x0B || c == 0x0C || c == 0x1C || c == 0x1D || c == 0x1E || c == 0x85 ||
           c == 0x2028 || c == 0x2029;
}

static int split_line(const uint32_t *line, size_t len, size_t max_chars, vecs *chunks) {
    vec norm = {0};
    vecs sents = {0}, clauses = {0}, packed = {0}, words = {0};
    int rc = -1;
    if (normalize_vec(line, len, &norm) || split_after(norm.v, norm.n, ".!?", &sents)) goto done;
    for (size_t s = 0; s < sents.n; s++) {
        vec *sent = &sents.v[s];
        if (!has_letter(sent)) continue;
        if (sent->n <= max_chars) {
            if (vecs_push(chunks, *sent)) goto done;
            *sent = (vec){0};
            continue;
        }
        vecs_free(&clauses), vecs_free(&packed);
        if (split_after(sent->v, sent->n, ",;:", &clauses) || pack(&clauses, max_chars, &packed)) goto done;
        for (size_t c = 0; c < packed.n; c++) {
            vec *clause = &packed.v[c];
            if (clause->n <= max_chars) {
                if (vecs_push(chunks, *clause)) goto done;
                *clause = (vec){0};
                continue;
            }
            /* balanced word groups (so a long clause doesn't end in a one-word tail); over-long words are cut */
            vecs_free(&words);
            for (size_t i = 0; i <= clause->n;) {
                size_t j = i;
                while (j < clause->n && clause->v[j] != ' ') j++;
                for (size_t k = i; k < j; k += max_chars) {
                    vec w = {0};
                    if (append_range(&w, clause->v + k, j - k < max_chars ? j - k : max_chars) || vecs_push(&words, w)) {
                        free(w.v);
                        goto done;
                    }
                }
                i = j + 1;
            }
            if (balanced(&words, (clause->n + max_chars - 1) / max_chars, chunks)) goto done;
        }
    }
    rc = 0;
done:
    free(norm.v);
    vecs_free(&sents), vecs_free(&clauses), vecs_free(&packed), vecs_free(&words);
    return rc;
}

size_t serce_split(const char *utf8, size_t max_chars, serce_text **out) {
    return serce_split_with_lexicon(utf8, max_chars, out, NULL);
}

size_t serce_split_with_lexicon(const char *utf8, size_t max_chars, serce_text **out, const serce_lexicon *lex) {
    vec text = {0}, converted = {0};
    vecs chunks = {0};
    *out = NULL;
    if (max_chars < 1 || vec_push_utf8(&text, utf8)) goto fail;
    size_t start = 0;
    for (size_t i = 0; i <= text.n; i++) {
        if (i < text.n && is_english_token(text.v[i])) text.v[i] = 0xFFFD;
        if (i < text.n && !is_line_break(text.v[i])) continue;
        if (i > start) {
            if (lex) {
                converted.n = 0;
                if (english_spans(lex, text.v + start, i - start, &converted) ||
                    split_line(converted.v, converted.n, max_chars, &chunks)) goto fail;
            } else if (split_line(text.v + start, i - start, max_chars, &chunks)) goto fail;
        }
        if (i + 1 < text.n && text.v[i] == '\r' && text.v[i + 1] == '\n') i++;
        start = i + 1;
    }
    free(converted.v);
    free(text.v);
    if (!chunks.n) {
        free(chunks.v);
        return 0;
    }
    serce_text *res = malloc(chunks.n * sizeof *res);
    if (!res) {
        vecs_free(&chunks);
        return 0;
    }
    for (size_t i = 0; i < chunks.n; i++) res[i] = (serce_text){chunks.v[i].v, chunks.v[i].n};
    size_t n = chunks.n;
    free(chunks.v);
    *out = res;
    return n;
fail:
    free(converted.v);
    free(text.v);
    vecs_free(&chunks);
    return 0;
}

void serce_chunks_free(serce_text *chunks, size_t n) {
    for (size_t i = 0; chunks && i < n; i++) free(chunks[i].cp);
    free(chunks);
}

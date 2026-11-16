#include <inttypes.h>
#include <regex.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    int64_t index;
    char *m0;
    const char *input;
} match_t;

static regex_t re;

/* returns a heap match object, or NULL when there is no match */
static match_t *find(const char *s) {
    regmatch_t m[1];
    if (regexec(&re, s, 1, m, 0) != 0) {
        return NULL;
    }
    match_t *r = (match_t *)malloc(sizeof(match_t));
    r->index = (int64_t)m[0].rm_so;
    // the match array's group 0 is a fresh string in js too
    r->m0 = strndup(s + m[0].rm_so, (size_t)(m[0].rm_eo - m[0].rm_so));
    r->input = s;
    return r;
}

static void drop(match_t *m) {
    if (m) {
        free(m->m0);
        free(m);
    }
}

static int64_t sum(match_t **table, int64_t count) {
    int64_t t = 0;
    for (int64_t j = 0; j < count; j++) {
        match_t *m = table[j];
        if (m) {
            t += m->index + (int64_t)strlen(m->m0) + (int64_t)strlen(m->input);
        }
    }
    return t;
}

int main(int argc, char **argv) {
    (void)argc;
    regcomp(&re, "x", REG_EXTENDED);
    int64_t n = strtoll(argv[1], NULL, 10);
    const char *s = argv[2];
    match_t *table[1024] = {0};

    int64_t total = 0;
    for (int64_t i = 0; i < n; i++) {
        drop(table[i & 1023]);
        table[i & 1023] = find(s);
        if ((i & 1023) == 1023) {
            total += sum(table, 1024);
        }
    }
    total += sum(table, n & 1023);
    for (int j = 0; j < 1024; j++) {
        drop(table[j]);
    }
    regfree(&re);

    printf("%" PRId64 "\n", total);
    return 0;
}

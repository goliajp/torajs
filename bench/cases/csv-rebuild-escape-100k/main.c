#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* mirrors main.rs: every rebuilt part is kept in a growing array until
   the line is done, then read back and freed */
static int64_t rebuild(const char *line) {
    char **out = NULL;
    size_t *lens = NULL;
    size_t count = 0;
    size_t cap = 0;
    const char *p = line;
    while (*p != '\0') {
        const char *start = p;
        while (*p != '\0' && *p != ',') {
            p++;
        }
        size_t len = (size_t)(p - start);

        /* mirrors main.rs: one exact-size heap allocation per part */
        char *s = malloc(len + 1);
        memcpy(s, start, len);
        s[len] = '|';
        if (count == cap) {
            cap = cap == 0 ? 4 : cap * 2;
            out = realloc(out, cap * sizeof(char *));
            lens = realloc(lens, cap * sizeof(size_t));
        }
        out[count] = s;
        lens[count] = len + 1;
        count++;

        if (*p == ',') {
            p++;
        }
    }
    int64_t total = 0;
    for (size_t i = 0; i < count; i++) {
        total += (int64_t)(unsigned char)out[i][0] + (int64_t)lens[i];
        free(out[i]);
    }
    free(out);
    free(lens);
    return total;
}

int main(int argc, char **argv) {
    (void)argc;
    int64_t total = 0;
    int64_t n = strtoll(argv[1], NULL, 10);
    const char *line = argv[2];
    for (int64_t i = 0; i < n; i++) {
        total += rebuild(line);
    }
    printf("%" PRId64 "\n", total);
    return 0;
}

#include <ctype.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* the last trimmed field: a view into the line, kept past the loop */
static const char *last_ptr = "";
static size_t last_len = 0;

static int64_t row_len(const char *line) {
    int64_t total = 0;
    const char *p = line;
    for (;;) {
        const char *comma = strchr(p, ',');
        size_t len = comma ? (size_t)(comma - p) : strlen(p);
        const char *start = p;
        const char *end = p + len;
        while (start < end && isspace((unsigned char)*start)) {
            start++;
        }
        while (end > start && isspace((unsigned char)*(end - 1))) {
            end--;
        }
        total += (int64_t)(end - start);
        last_ptr = start;
        last_len = (size_t)(end - start);
        if (!comma) {
            break;
        }
        p = comma + 1;
    }
    return total;
}

int main(int argc, char **argv) {
    (void)argc;
    int64_t total = 0;
    int64_t n = strtoll(argv[1], NULL, 10);
    for (int64_t i = 0; i < n; i++) {
        total += row_len("  alpha , beta , gamma , delta , epsilon , zeta  ");
    }
    printf("%" PRId64 "\n", total);
    printf("[%.*s]\n", (int)last_len, last_ptr);
    return 0;
}

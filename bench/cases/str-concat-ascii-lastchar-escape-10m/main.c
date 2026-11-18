#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv) {
    (void)argc;
    const char *heads[2] = {argv[2], argv[3]};
    size_t head_lens[2] = {strlen(argv[2]), strlen(argv[3])};
    int64_t n = strtoll(argv[1], NULL, 10);
    char *ring[8] = {0};
    int64_t total = 0;
    for (int64_t i = 0; i < n; i++) {
        /* head + 'x' builds a fresh string of exactly the combined length */
        const char *head = heads[i & 1];
        size_t head_len = head_lens[i & 1];
        size_t len = head_len + 1;
        char *s = malloc(len + 1);
        memcpy(s, head, head_len);
        s[head_len] = 'x';
        s[len] = 0;
        free(ring[i & 7]);
        ring[i & 7] = s;
        total = total + (int64_t)(unsigned char)s[len - 1];
    }
    printf("%" PRId64 "\n%s\n", total, ring[(n - 1) & 7]);
    return 0;
}

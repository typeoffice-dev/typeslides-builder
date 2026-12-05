/* Finds the generator states that give a run of observed random-transition draws.
 *
 * Usage: fit <draws file> [<stride>]
 * The draws file holds one line per observed transition, in show order: the draws (0 to 44) the
 * transition seen may come from, separated by spaces. Every 32-bit state is tried as the state
 * before the first draw; the generator steps `state = state * 214013 + 2531011` and draws
 * `((state >> 16) & 0x7fff) % 45`. Prints each state whose draws fall in the observed sets for
 * the first `LEAD` transitions and how many of all the transitions its run then explains. With a
 * stride, the generator steps that many times per transition and the last step's draw is the one
 * observed.
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MAX 256
#define LEAD 12

static uint64_t allowed[MAX];

int main(int argc, char **argv) {
    if (argc != 2 && argc != 3) {
        fprintf(stderr, "usage: fit <draws file> [<stride>]\n");
        return 2;
    }
    FILE *f = fopen(argv[1], "r");
    if (!f) {
        perror(argv[1]);
        return 2;
    }
    int n = 0;
    char line[1024];
    while (n < MAX && fgets(line, sizeof line, f)) {
        uint64_t mask = 0;
        for (char *t = strtok(line, " \n"); t; t = strtok(NULL, " \n")) {
            int d = atoi(t);
            if (d >= 0 && d < 45) mask |= 1ULL << d;
        }
        allowed[n++] = mask;
    }
    fclose(f);
    int stride = argc == 3 ? atoi(argv[2]) : 1;
    if (stride < 1) stride = 1;
    uint32_t mul = 1, add = 0;
    for (int k = 0; k < stride; k++) {
        add = add * 214013u + 2531011u;
        mul = mul * 214013u;
    }
    int lead = n < LEAD ? n : LEAD;
    long found = 0;
    for (uint64_t s0 = 0; s0 <= 0xffffffffULL; s0++) {
        uint32_t s = (uint32_t)s0;
        int i = 0;
        for (; i < lead; i++) {
            s = s * mul + add;
            if (!(allowed[i] >> (((s >> 16) & 0x7fff) % 45) & 1)) break;
        }
        if (i < lead) continue;
        int explained = lead;
        for (; i < n; i++) {
            s = s * mul + add;
            if (allowed[i] >> (((s >> 16) & 0x7fff) % 45) & 1) explained++;
        }
        printf("state %llu explains %d of %d\n", (unsigned long long)s0, explained, n);
        if (++found > 50) break;
    }
    printf("states found: %ld\n", found);
    return 0;
}

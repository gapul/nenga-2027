#include <stdio.h>
#include <string.h>

typedef struct { int x, y, radius; } Circle;
typedef struct { Circle disc; } Flag;

int main(int argc, char **argv) {
    char country[32];
    if (argc != 2 || strcmp(argv[1], "--preview") ||
        !fgets(country, sizeof country, stdin) || strcmp(country, "Japan\n"))
        return 1;
    Flag flag = {{80, 34, 21}};
    Circle sun = flag.disc;
    for (int p = 0; p <= 100; ++p) {
        sun.y = 81 - 47 * p / 100;
        fprintf(stderr, "\rsunrise [");
        for (int i = 0; i < 28; ++i)
            fputc(i < 28*p/100 ? '=' : i == 28*p/100 ? '>' : ' ', stderr);
        fprintf(stderr, "] %3d%%", p);
    }
    fputc('\n', stderr);
    return sun.y != flag.disc.y;
}

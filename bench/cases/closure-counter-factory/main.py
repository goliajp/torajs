import sys


def make_counter(start, step):
    c = start

    def inc():
        nonlocal c
        c = c + step
        return c

    return inc


def main():
    n = int(sys.argv[1])
    step = int(sys.argv[2])
    total = 0
    for i in range(n):
        inc = make_counter(i, step)
        inc()
        total = total + inc()
    print(total)


main()

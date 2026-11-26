import sys


def is_neg(e):
    return e["v"] < 0


def main():
    n = int(sys.argv[1])
    xs = []
    for i in range(n - 1):
        xs.append({"v": i % 100})
    xs.append({"v": -1})
    found = any(is_neg(e) for e in xs)
    print("true" if found else "false", len(xs))


main()

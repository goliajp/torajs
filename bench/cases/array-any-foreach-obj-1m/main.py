import sys


def main():
    n = int(sys.argv[1])
    xs = []
    for i in range(n):
        xs.append({"v": i % 100})
    total = 0
    for e in xs:
        total = total + e["v"]
    print(total, len(xs))


main()

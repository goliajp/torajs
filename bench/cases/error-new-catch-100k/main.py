import sys

def trial(i):
    try:
        raise Exception("err" + str(i))
    except Exception as e:
        return len(e.args[0])


total = 0
for i in range(int(sys.argv[1])):
    total = total + trial(i)
print(total)

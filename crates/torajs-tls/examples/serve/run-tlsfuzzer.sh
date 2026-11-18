#!/bin/sh
# Runs the tlsfuzzer TLS 1.3 scripts against the serve example, one
# certificate group of tlsfuzzer.json at a time.
#
#   run-tlsfuzzer.sh <tlsfuzzer root> <serve executable> [out dir] [group]
#
# tlsfuzzer's runner (tests/scripts_retention.py) has to run from the
# tlsfuzzer root and reads scripts from scripts/<name>, so the keys and
# certificates are copied to <root>/torajs/, where tlsfuzzer.json points;
# the client certificates and keys go there as client-<name>.{crt,key}.pem.
# Each group leaves <group>.stdout, <group>.stderr and <group>.rc
# (exit status and seconds) in the out directory, <root>/torajs/out by
# default. PYTHON picks the interpreter, python3 by default.
set -eu

[ $# -ge 2 ] || {
	echo "usage: run-tlsfuzzer.sh <tlsfuzzer root> <serve executable> [out dir] [group]" >&2
	exit 2
}
root=$(cd "$1" && pwd)
serve=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
here=$(cd "$(dirname "$0")" && pwd)
data=$here/../../tests/data/server
client=$here/../../tests/data/client
out=${3:-$root/torajs/out}
only=${4:-}
python=${PYTHON:-python3}

[ -f "$root/tests/scripts_retention.py" ] || {
	echo "$root is not a tlsfuzzer checkout" >&2
	exit 2
}
mkdir -p "$root/torajs" "$out"
for f in rsa2048 p256 p384; do
	cp "$data/$f.key.der" "$data/$f.crt.der" "$root/torajs/"
done
cp "$data/ca.crt.der" "$root/torajs/"
# the client side: the root the server trusts, and the certificates and
# keys tlsfuzzer authenticates with, which it reads as PEM
cp "$client/ca.crt.der" "$root/torajs/client-ca.crt.der"
for f in p256 p384 rsa2048; do
	"$python" -c 'import base64, sys
for der, label, out in zip(*[iter(sys.argv[1:])] * 3):
    b64 = base64.b64encode(open(der, "rb").read()).decode()
    lines = [b64[i:i + 64] for i in range(0, len(b64), 64)]
    pem = ["-----BEGIN %s-----" % label] + lines + ["-----END %s-----" % label]
    open(out, "w").write("\n".join(pem) + "\n")' \
		"$client/$f.crt.der" CERTIFICATE "$root/torajs/client-$f.crt.pem" \
		"$client/$f.key.der" "PRIVATE KEY" "$root/torajs/client-$f.key.pem"
done

groups=$("$python" -c 'import json, sys
for g in json.load(open(sys.argv[1])): print(g["group"])' "$here/tlsfuzzer.json")

status=0
for g in $groups; do
	[ -z "$only" ] || [ "$only" = "$g" ] || continue
	"$python" -c 'import json, sys
config = [g for g in json.load(open(sys.argv[1])) if g["group"] == sys.argv[2]]
json.dump(config, open(sys.argv[3], "w"), indent=1)' \
		"$here/tlsfuzzer.json" "$g" "$root/torajs/$g.json"
	start=$(date +%s)
	rc=0
	(cd "$root" && "$python" tests/scripts_retention.py "torajs/$g.json" "$serve" 1024) \
		>"$out/$g.stdout" 2>"$out/$g.stderr" || rc=$?
	end=$(date +%s)
	echo "rc=$rc seconds=$((end - start))" >"$out/$g.rc"
	echo "$g: rc=$rc seconds=$((end - start))"
	[ "$rc" -eq 0 ] || status=1
done
exit "$status"

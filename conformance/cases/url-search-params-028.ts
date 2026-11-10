// once a key's lone surrogate is replaced, only a name holding U+FFFD
// can meet an earlier one: ordinary keys after it keep their own place
// and value, a key spelled with U+FFFD that meets no earlier name is
// added, and a lone surrogate that converts to an earlier name updates
// that name in place
const r: any = {};
r["\uD800"] = "lone";
r.a = "1";
r["b�"] = "2";
r.c = "3";
r["b\uDC00"] = "4";
r["�c"] = "5";
r.d = "6";
r["\uDBFF"] = "7";
console.log(new URLSearchParams(r).toString());
// many ordinary keys after a replaced one all stay, in order
const m: any = { "x\uD800": "s" };
for (let i = 0; i < 300; i++) {
  m["k" + i] = "v" + i;
}
const p = new URLSearchParams(m);
let n = 0;
let ordered = true;
for (const [k, v] of p) {
  if (n > 0 && (k !== "k" + (n - 1) || v !== "v" + (n - 1))) {
    ordered = false;
  }
  n++;
}
console.log(n, ordered, p.get("x�"), p.get("k299"));

// §6.1.7 array index: a canonical numeric string below 2^32 - 1.
// "01", "-1", "1.5" and "4294967295" are ordinary string keys and keep
// their creation order; "4294967294" and "0" sort first.
type E = {
  "01": number;
  "-1": number;
  "4294967295": number;
  "4294967294": number;
  x: number;
  "0": number;
  "1.5": number;
};
const e: E = { "01": 1, "-1": 2, "4294967295": 3, "4294967294": 4, x: 5, "0": 6, "1.5": 7 };
console.log(Object.keys(e).join("|"));
console.log(JSON.stringify(e));
const s: string[] = [];
for (const k in e) s.push(k);
console.log(s.join("|"));
console.log(Object.values(e).join("|"));

type S = { s: string; 5: string; t: string };
const u: S = { s: "a", 5: "b", t: "c" };
console.log(Object.values(u).join("|"));
console.log(Object.entries(u).map(([k, v]) => k + "=" + v).join("|"));

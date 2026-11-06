// `?.` on a nullable built-in instance reads the members the plain
// `.` reads: `size`, `source`, `flags`, a method value or call
const far = process.argv.length > 99;
const m: Map<string, number> | undefined = far ? undefined : new Map<string, number>([["a", 1]]);
const u: Map<string, number> | undefined = far ? new Map<string, number>() : undefined;
console.log(m?.size, u?.size);
console.log(m?.get("a"), u?.get("a"), m?.has("a"), u?.has("a"));
console.log(typeof m?.get, typeof u?.get);
const s: Set<string> | undefined = far ? undefined : new Set(["a", "b"]);
const sn: Set<string> | null = far ? new Set<string>() : null;
console.log(s?.size, sn?.size);
const r: RegExp | undefined = far ? undefined : /ab+/g;
const ru: RegExp | undefined = far ? /x/ : undefined;
console.log(r?.source, r?.flags, r?.global, ru?.source);
const d: Date | undefined = far ? undefined : new Date(5);
console.log(d?.getTime(), typeof d?.getTime);
function sz(q: Map<string, number> | undefined): number {
  return q?.size ?? -1;
}
console.log(sz(m), sz(u));

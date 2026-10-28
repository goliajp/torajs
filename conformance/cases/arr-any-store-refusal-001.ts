// an Array<any> element store refuses a non-writable index, a frozen
// array, and a new index past a locked length; an accessor index runs
// its setter
function t(label: string, f: () => void): void {
  try { f(); console.log(label, "stored"); } catch (e) { console.log(label, e instanceof TypeError); }
}
const a: number[] = [1, 2, 3];
Object.defineProperty(a, 1, { writable: false });
t("ro-index", () => { a[1] = 9; });
t("rw-index", () => { a[0] = 8; });
t("append", () => { a[3] = 4; });
console.log(a.join(","), a.length);
const s: string[] = ["p", "q"];
Object.defineProperty(s, 0, { value: "z", writable: false });
let tmp = "w" + s.length;
t("ro-str", () => { s[0] = tmp; });
t("rw-str", () => { s[1] = tmp + "!"; });
console.log(s.join(","), tmp);
const f: any[] = [1, "x", 3];
Object.freeze(f);
t("frozen", () => { f[1] = 9; });
t("frozen-append", () => { f[3] = 9; });
console.log(f.join(","), f.length);
let seen = 0;
const g: number[] = [1, 2];
Object.defineProperty(g, 0, { get() { return 40; }, set(v: number) { seen = v; } });
t("setter", () => { g[0] = 5; });
console.log(g[0], seen);
const h: number[] = [1, 2, 3];
Object.defineProperty(h, "length", { writable: false });
t("len-ro-append", () => { h[3] = 4; });
t("len-ro-in", () => { h[2] = 7; });
console.log(h.join(","), h.length);

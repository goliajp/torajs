// what an out-of-range split element looks like to its consumers
const p = "/a?b".split("?");
console.log(p[5] === undefined, typeof p[5], p[5] == null);
console.log(p[5] === "undefined", p[5] === "x", p[5] !== "undefined");
console.log(p[5]?.length, p[5] ?? "dflt");
console.log(p[5] ? "T" : "F", p[1] ? "T" : "F", p[5] || "d", p[5] && 1);
if (!p[5]) console.log("falsy");
const f = (x: string) => typeof x + ":" + x;
const g = (x: string | undefined) => (x === undefined ? "U" : x);
console.log(f(p[5]), g(p[5]), g(p[1]));
try { console.log(p[5].length); } catch (e) { console.log((e as Error).name); }
try { console.log(p[5].charCodeAt(0)); } catch (e) { console.log((e as Error).name); }
try { console.log(p[5].slice(1)); } catch (e) { console.log((e as Error).name); }
console.log(p[1].toUpperCase());
const x = p[7];
console.log(typeof x, x === undefined, x === "undefined", x ?? "d", x ? "T" : "F", x || "d2");
try { console.log(x.length); } catch (e) { console.log((e as Error).name); }
const [a, b, c] = "/a?b".split("?");
console.log(a, b, c, c === undefined);
const [d1, d2, d3, d4] = "1,2".split(",");
console.log(d1, d2, d3, d4, typeof d3, d4 ?? "dd");
const url = "/path";
const [path, query] = url.split("?");
console.log(path, query ?? "none");
const parts = url.split("?");
console.log(parts[1] === undefined ? "noq" : parts[1]);
const boxed: any = p[5];
console.log([p[5]], boxed, typeof boxed, boxed === undefined);
console.log(JSON.stringify({ k: p[5], j: p[1] }), JSON.stringify([p[5]]));
function len(y: string): number { return y.length; }
function run(line: string, k: number): number { const q = line.split(","); return len(q[k]); }
console.log(run("a,bb", 1));
try { console.log(run("a,bb", 5)); } catch (e) { console.log((e as Error).name); }

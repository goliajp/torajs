// arguments in front of a spread are all evaluated before the spread
// source is read, and only then is anything appended
const c1: number[] = [1, 2];
c1.push(c1.length, ...c1);
console.log(c1.length, c1.join(","));

const c2: number[] = [];
c2.push(c2.length, ...c2);
console.log(c2.length, c2.join(","));

const c3: number[] = [1, 2];
const d3: number[] = [9];
c3.push(0, c3.length, ...d3);
console.log(c3.length, c3.join(","));

const c4: number[] = [1, 2];
c4.push(c4.pop()!, ...c4);
console.log(c4.length, c4.join(","));

const c5: number[] = [1, 2];
c5.push(c5.push(5), ...c5);
console.log(c5.length, c5.join(","));

const c6: number[] = [1, 2, 3];
c6.push(c6.shift()!, c6.shift()!, ...c6);
console.log(c6.length, c6.join(","));

const log7: string[] = [];
function t7(s: string): number {
  log7.push(s);
  return s.length;
}
const c7: number[] = [7];
c7.push(t7("a"), t7("bb"), 3, t7("ccc"), ...c7);
console.log(c7.length, c7.join(","), log7.join(""));

const a8: any[] = [1, "b"];
a8.push(3);
a8.push(a8.length, ...a8);
console.log(a8.length, a8.join(","));

type E = { a: number | string };
const x9: E[] = [{ a: "s" }];
const y9: E[] = [{ a: 2 }, { a: "t" }];
x9.push({ a: 1 }, ...y9);
x9.push({ a: "u" }, ...x9);
console.log(x9.length, x9.map((e) => typeof e.a + ":" + e.a).join(","));

const x10: number[][] = [[1]];
const y10: number[][] = [[2, 3]];
x10.push([], ...y10);
x10.push([4.5], ...x10);
console.log(x10.length, x10.map((r) => r.length + ":" + r.join("/")).join(","));

const x11: string[][] = [];
const y11: string[][] = [["q"]];
x11.push([], ...y11);
x11[0].push("z");
console.log(x11.length, x11.map((r) => r.join("")).join(","));

const fs12: ((n: number) => number)[] = [(n) => n + 1];
fs12.push((n) => n * n, ...fs12);
console.log(fs12.length, fs12.map((f) => f(3)).join(","));

const h13 = 0.5;
const x13: number[] = [1, 2];
x13.push(h13 * 3, ...x13);
console.log(x13.length, x13.join(","));

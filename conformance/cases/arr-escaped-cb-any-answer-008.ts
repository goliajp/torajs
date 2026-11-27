// a callback reading `arguments` is handed the elements of an array
// whose alias escaped as they are, and answers in their kind
const q: any = [1, 2];
let m: string[] = [];
m = q as string[];
const seen: any[] = [];
m.forEach(function (v: string): string {
  seen.push(arguments[1], typeof arguments[0]);
  return v;
});
console.log(JSON.stringify(seen));

console.log(JSON.stringify(m.map(function (v: string): string {
  return v + arguments.length;
})));

let saved: any = null;
function keep(a: any): void {
  saved = a;
}
const kept = m.filter(function (v: string): string {
  keep(arguments);
  return v;
});
console.log(JSON.stringify(kept), typeof saved[0], saved.length);

const out: string[] = [];
m.forEach(function (v: string): string {
  void arguments;
  out.push(typeof v);
  return v;
});
console.log(JSON.stringify(out));

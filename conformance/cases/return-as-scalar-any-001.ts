function gb(v: any): boolean { return v as boolean }
function gn(v: any): number { return v as number }
function gs(v: any): string { return v as string }
function gl(): string { const a: any = JSON.parse('"own"'); return a as string }
function gm(o: { x: any }): string { return o.x as string }
const vals = ['true', 'false', '1', '0', '"x"', '""', 'null', '{"a":1}'];
for (const t of vals) {
  const b = gb(JSON.parse(t));
  console.log(t, b ? "T" : "F", !b);
}
console.log(gn(JSON.parse("5")) + gn(JSON.parse("2.5")));
const s = gs(JSON.parse('"abc"'));
console.log(s.length, s);
console.log(gl(), gm({ x: JSON.parse('"mem"') }));
let n = 0;
for (let i = 0; i < 1000; i++) {
  n += gs(JSON.parse('"ab"')).length + gl().length + gm({ x: JSON.parse('"m"') }).length;
}
console.log(n);

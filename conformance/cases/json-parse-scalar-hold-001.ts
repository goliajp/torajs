// A binding annotated `number`, `string` or `boolean` and initialized
// by JSON.parse holds the parsed value as it is: the annotation has no
// run-time meaning, so a value of another kind is kept, not rejected.
const n: number = JSON.parse('"x"');
console.log(n * 2, typeof n, n);
const s: string = JSON.parse("42");
console.log(s + 1, typeof s);
const b: boolean = JSON.parse("[1,2]");
console.log(typeof b, Array.isArray(b), b ? "truthy" : "falsy");
const m: number = JSON.parse("2.5");
console.log(m * 2, typeof m);

function inner(text: string): void {
  const v: number = JSON.parse(text);
  console.log(v + 1, typeof v);
  let w: string = JSON.parse(text);
  console.log(w, typeof w);
  w = JSON.parse('"later"');
  console.log(w.length);
}
inner("7");
inner('"seven"');
inner("null");

const o: number = JSON.parse('{"a":1}').a;
const p: number = JSON.parse('{"a":"one"}').a;
console.log(o + 1, p + 1, typeof p);

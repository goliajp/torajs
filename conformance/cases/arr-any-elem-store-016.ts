// a `string[]` handed values of any kind and read only by `push` and
// `join`: each element keeps the value as given, `join` spells it
function packed(v: any): string {
  const name: any = v;
  const parts: string[] = [];
  parts.push(name);
  parts.push("|");
  const more = parts;
  more.push(name);
  return parts.join("");
}
console.log(packed(JSON.parse('"a"')));
console.log(packed(JSON.parse("5")), packed(JSON.parse("null")), packed(true));
console.log(packed({ toString: () => "obj" }), packed([1, 2]));
let top: string[] = [];
const w: any = JSON.parse("[3]");
top.push(w);
top.push(w[0]);
console.log(top.join("-"));

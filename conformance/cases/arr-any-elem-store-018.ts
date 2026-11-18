// a `string[]` handed values of any kind and also read by index, by
// `length` and by `for...of`: each read sees the value as given
function collect(v: any): string {
  const name: any = v;
  const parts: string[] = [];
  parts.push(name);
  parts.push("z");
  let out = "";
  for (const p of parts) out += typeof p;
  return out + " " + typeof parts[0] + " " + parts.length;
}
console.log(collect(JSON.parse("1")), collect("s"), collect(JSON.parse("null")));

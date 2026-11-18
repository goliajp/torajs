// the same function called with a typed and with an `any` argument:
// both copies hand their `string[]` a value of any kind, read only by
// `push` and `join`
function pack(prefix: string, src: string): string {
  const v: any = JSON.parse(src);
  const parts: string[] = [];
  parts.push(prefix);
  parts.push(v);
  return parts.join(":");
}
const typed = "t";
const loose: any = JSON.parse("7");
console.log(pack(typed, '"x"'), pack(loose, "8"), pack(loose, "null"));

// A var read before its declaration reads undefined (§10.2.11 step 27,
// §14.3.2) in every expression position: typeof, a template literal, a
// conditional, an argument, an array or object literal element, a
// comparison, a nullish default and a closure body.
function g(): void {
  console.log("typeof", typeof n, typeof s);
  console.log("template", `${n}|${s}`);
  console.log("cond", n === undefined ? "u" : "d", s ? "t" : "f");
  console.log("arg", String(s), String(n));
  const arr = [n, n];
  const obj = { k: s, j: n };
  console.log("lit", arr.length, arr[0] === undefined, obj.k === undefined, obj.j === undefined);
  console.log("cmp", n == null, s == null, n !== n);
  console.log("nullish", n ?? -1, s ?? "dflt");
  const later = (): string => `${n}/${s}`;
  console.log("closure", later());
  var n: number = 7;
  var s: string = "z";
  console.log("after", later(), n ?? -1, s ?? "dflt");
}
g();

// the Iterator constructor's statics are its own properties, reachable
// through an untyped reference too
const I: any = Iterator;
for (const name of ["from", "concat", "zip", "zipKeyed"]) {
  const d = Object.getOwnPropertyDescriptor(I, name);
  console.log(
    name,
    Object.prototype.hasOwnProperty.call(I, name),
    typeof I[name],
    d !== undefined && d.value === I[name],
    d && d.writable,
    d && d.enumerable,
    d && d.configurable,
  );
}
console.log(JSON.stringify(Object.getOwnPropertyNames(I).filter((n) => n !== "prototype" && n !== "length" && n !== "name").sort()));
console.log(JSON.stringify([...I.zip([[1, 2], ["a", "b"]])]));

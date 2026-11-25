// a `declare` with its declaration on the next line is a read of an
// unbound name, then the declaration; `declare:` is a label
try {
  declare
  const x = 1
  console.log("unreached", x);
} catch (e: any) {
  console.log(e instanceof ReferenceError, e.message);
}
declare: for (;;) {
  break declare;
}
console.log("done");

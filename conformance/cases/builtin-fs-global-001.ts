// a module that never imports `fs` has no `fs` binding: the member
// call reads an unresolvable reference and throws a ReferenceError,
// and typeof answers "undefined" without throwing
try {
  // @ts-ignore
  const s = fs.readFileSync("/etc/hosts", "utf8");
  console.log("no throw", typeof s);
} catch (e) {
  console.log(e instanceof ReferenceError);
  console.log((e as Error).name);
  console.log((e as Error).message);
}
try {
  // @ts-ignore
  console.log(fs.existsSync("/"));
} catch (e) {
  console.log((e as Error).message);
}
// @ts-ignore
console.log(typeof fs);
// @ts-ignore
console.log(typeof fs_promises);
const read = () => {
  // @ts-ignore
  return fs.existsSync("/");
};
try {
  console.log(read());
} catch (e) {
  console.log(e instanceof ReferenceError, (e as Error).message);
}
const cond = false;
if (cond) {
  // @ts-ignore
  fs.unlinkSync("/nonexistent");
}
console.log("end");

// a compound assignment or update of a class's own name in its
// heritage reads the name first, and the name is bound and still
// uninitialized there (§15.7.14 steps 3-8, §9.1.1.1.5 step 3): each
// raises a ReferenceError before anything is stored
class Base {}
function mix(c: any): any {
  return c;
}
const seen: string[] = [];
function probe(label: string, f: () => unknown): void {
  try {
    seen.push(label + " " + typeof f());
  } catch (e) {
    seen.push(label + " " + (e instanceof ReferenceError));
  }
}
probe("add", () => {
  class K extends mix((K += 1, Base)) {}
  return K;
});
probe("or", () => {
  class K extends mix((K ||= Base)) {}
  return K;
});
probe("dec", () => {
  class K extends mix((--K, Base)) {}
  return K;
});
probe("expr add", () => class K extends mix((K += 1, Base)) {});
probe("expr or", () => class K extends mix((K ||= Base)) {});
probe("expr dec", () => class K extends mix((--K, Base)) {});
console.log(seen.join(", "));

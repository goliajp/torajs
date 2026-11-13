// A program that declares its own top-level `self` keeps it: every
// read reaches the declaration, not the global object.
const self = { name: "mine", n: 2 };
console.log(self.name, typeof self, self.n * 3);
function show(): string {
  return self.name;
}
console.log(show(), (self as unknown) === globalThis);

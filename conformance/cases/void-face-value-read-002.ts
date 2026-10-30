// Calls through `=> void` parameters read the value of the function
// the slot holds: through a capture, with a string argument, as an
// optional call, through `.call`, and returned from a method.
function outer(cb: () => void) {
  const g = () => cb();
  console.log(g());
}
outer(() => 3);

function s1(f: (s: string) => void) {
  console.log(f("abc"));
}
s1((s) => s.slice(1));

function opt(f?: () => void) {
  console.log(f?.());
}
opt(() => 4);

function cl(f: (x: number) => void) {
  console.log(f.call(null, 5));
}
cl((x) => x + 1);

class K {
  run(f: () => void) {
    return f();
  }
}
console.log(new K().run(() => "k") as any);

// a statement call discards the value and leaves the slot's other
// reads alone
function both(f: () => void) {
  f();
  console.log(f());
}
both(() => [1, 2]);

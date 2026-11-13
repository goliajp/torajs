// The injected performance object and a class expression's instance both
// satisfy a structural parameter type; neither may be refused at compile
// time (a legal program bun runs).
function elapsed(p: { now(): number }): boolean {
  return p.now() >= 0;
}
console.log(elapsed(performance));
const K = class {
  now(): number {
    return 1;
  }
};
console.log(elapsed(new K()));
const clocks: { now(): number }[] = [performance, new K()];
console.log(clocks.map((c) => typeof c.now()).join(","));

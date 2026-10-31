// A function declaration passed for a parameter typed by an alias of a
// union alias, by a generic union alias, or by a union made only of
// function types.
type D = string | (() => number);
type C = D;
function one(): number { return 1; }
function run(c: C): number { return typeof c === "string" ? c.length : c(); }
console.log(run(one), run("abc"));
type G<X> = X | (() => X);
function seven(): number { return 7; }
function get(g: G<number>): number { return typeof g === "number" ? g : g(); }
console.log(get(seven), get(5));
function two(): number { return 2; }
function word(): string { return "w"; }
function pick(f: (() => number) | (() => string)): string { return String(f()); }
console.log(pick(two), pick(word));
type E = (() => number) | (() => string);
function pick2(f: E): string { return typeof f + ":" + f(); }
console.log(pick2(two), pick2(word));

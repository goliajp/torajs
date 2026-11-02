// a module only import() reaches: its typed vars read undefined until
// their declarations run, and the values after
export function px(): string { return typeof b + ":" + b + ":" + (b + 1); }
export function pf(): string { return typeof f + ":" + typeof arr + ":" + arr; }
console.log("m head", px(), pf());
export var b: number = 2;
export var f = (n: number): number => n + b;
export var arr = [1, 2, 3];
console.log("m tail", px(), pf());

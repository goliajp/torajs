// A module only import() reaches binds its typed `var`s to undefined
// when it is instantiated: one that only its initializer writes, and
// one that a later update writes too; the first is not exported.
export function peek(): string {
  return `${typeof n} ${n === undefined} ${typeof c} ${c === undefined}`;
}
console.log("m head", peek());
var n: number = 5;
export var c: number = 1;
c++;
console.log("m tail", peek());

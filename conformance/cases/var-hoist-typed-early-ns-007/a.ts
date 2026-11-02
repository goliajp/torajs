// §16.2.1.6.4 — vars without an initializer that a function writes
// before their declarations: the namespace object b holds over this
// module reads what was written
import { peek, probe } from "./b.ts";
probe();
console.log("a head", peek());
export var s: string;
export var arr: number[];
export var o: { k: number };
console.log("a tail", peek());
export function put(): void {
  s = "w";
  arr = [9];
  o = { k: 1 };
}

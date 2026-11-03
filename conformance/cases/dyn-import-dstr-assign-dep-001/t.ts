import { a, b, read } from "./d.ts";

console.log("t runs", a, b, read());
export function both(): string {
  return a + " " + b + " | " + read();
}

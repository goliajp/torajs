import defer * as me from "./dep.ts";

console.log("dep start");
await Promise.resolve(0);

let seen = "none";
try {
  me.foo;
  seen = "read";
} catch (e) {
  seen = e instanceof TypeError ? "TypeError" : "other";
}

export const foo = 3;

export function status(): string {
  return seen;
}

import { helper } from "./dep.ts";
export function id<helper>(x: helper): helper {
  return x;
}
export function t2() {
  return helper() + id("?");
}

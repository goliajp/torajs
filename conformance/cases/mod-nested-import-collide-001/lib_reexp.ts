import { helper } from "./dep.ts";
export { helper };
export function use() {
  return helper() + "~";
}

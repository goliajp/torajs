import { f as helper } from "./dep.ts";
export function r(n: number) {
  const inc = (helper: number) => helper + 1;
  return helper() + inc(n);
}

import { f } from "pkg";
import type { U } from "pkg";

export function k(): number {
  const a: U = 1;
  return f(a);
}

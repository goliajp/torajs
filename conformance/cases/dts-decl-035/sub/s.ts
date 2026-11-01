import { f } from "pkg";

export function s() {
  return [1, 2].map((v) => f(v)).join("/") + " " + f(null as any);
}

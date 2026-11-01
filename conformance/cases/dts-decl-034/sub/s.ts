import { lit, opt, und, bool, big } from "pkg";

export function s() {
  return [lit("a"), opt(1, "y"), und(undefined), bool(1 > 0), big(1n)].join(" ");
}

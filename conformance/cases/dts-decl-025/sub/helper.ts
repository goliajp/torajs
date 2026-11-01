import type { Name } from "pkg";
import { greet } from "pkg";

export function label(): Name {
  return greet("sub");
}

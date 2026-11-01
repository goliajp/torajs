import { inc, type Box } from "pkg";

export function boxed(): Box {
  return { value: inc(2) };
}

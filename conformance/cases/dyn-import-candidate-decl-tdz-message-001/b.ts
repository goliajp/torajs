import { read } from "./a.ts";
export function ready() { return "yes"; }
try {
  console.log("b read", read());
} catch (e) {
  const err = e as Error;
  console.log(err instanceof ReferenceError, err.name, err.message);
}

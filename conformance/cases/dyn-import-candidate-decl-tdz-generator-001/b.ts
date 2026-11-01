import { gen, genK } from "./a.ts";
export function ready() {
  return "yes";
}
try {
  console.log("b gen", gen().next().value);
} catch (e) {
  console.log("b gen threw", e instanceof ReferenceError);
}
((g) => {
  console.log("b genK first", g.next().value);
  try {
    console.log("b genK second", g.next().value);
  } catch (e) {
    console.log("b genK second threw", e instanceof ReferenceError);
  }
})(genK());

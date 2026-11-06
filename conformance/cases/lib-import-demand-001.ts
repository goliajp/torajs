// one or two names out of a built-in module: what the program never
// names is not needed, what it names behaves as with the whole module
import { strictEqual, AssertionError } from "node:assert";
import { format } from "node:util";

function headline(e: unknown): string {
  return String((e as Error).message).split("\n")[0];
}

strictEqual(1, 1);
strictEqual("a", "a", "never shown");
console.log(format("%d apples and %s, %j", 3, "pears", { a: [1, 2] }));
console.log(format("extra", 1, "two"), format("%s", "only"));

try {
  strictEqual(1, 2);
} catch (e: any) {
  console.log(e instanceof AssertionError, e instanceof Error, e.name, e.code, e.operator);
  console.log(e.actual, e.expected, e.generatedMessage, headline(e));
}
try {
  strictEqual({ a: 1 }, { a: 1 }, "same shape, another object");
} catch (e: any) {
  console.log(e.generatedMessage, headline(e));
}
try {
  strictEqual(NaN, 0 / 0);
  strictEqual(0, -0);
} catch (e: any) {
  console.log(e.operator, e.actual, Object.is(e.expected, -0));
}
const mine = new RangeError("thrown as is");
try {
  strictEqual("x", "y", mine);
} catch (e) {
  console.log(e === mine);
}
console.log(new AssertionError({ message: "by hand", actual: 1, expected: 2, operator: "op" }).toString());

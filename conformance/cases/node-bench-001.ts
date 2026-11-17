// normalize: test-durations
// `bench` outside a bench build throws vitest's error, `describe` runs
// its body, and a program that imports `bench` still runs node:test's
// tests
import { bench, describe } from "tr:bench";
import { test } from "node:test";

describe("group", () => {
  try {
    bench("x", () => {});
    console.log("no throw");
  } catch (e: any) {
    console.log(`${e.name}: ${e.message}`);
  }
});
test("still runs", () => {
  console.log("test ran");
});

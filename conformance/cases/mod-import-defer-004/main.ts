// a deferred module that throws while it evaluates throws the same value
// at every later read; a deferred module that reads its own deferred
// namespace while it is evaluating gets a TypeError there
import defer * as bad from "./bad.ts";
import defer * as selfish from "./selfish.ts";

function attempt(f: () => unknown): string {
  try {
    return "ok " + String(f());
  } catch (e) {
    return "threw " + (e instanceof Error ? e.message : String(e));
  }
}

const first = attempt(() => bad.x);
const second = attempt(() => bad.x);
console.log(first, "|", second);
console.log(attempt(() => selfish.seen), attempt(() => selfish.seen));

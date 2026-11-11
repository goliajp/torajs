// a timer function handed a callback that is not callable, or none,
// throws a TypeError coded ERR_INVALID_ARG_TYPE and arms nothing
const cases: [string, () => unknown][] = [
  ["setTimeout(5)", () => setTimeout(5 as any)],
  ["setTimeout()", () => (setTimeout as any)()],
  ["setTimeout(undefined)", () => setTimeout(undefined as any)],
  ["setTimeout(null)", () => setTimeout(null as any)],
  ["setTimeout('x')", () => setTimeout("x" as any)],
  ["setTimeout({})", () => setTimeout({} as any)],
  ["setTimeout(1n)", () => setTimeout(1n as any)],
  ["setInterval('x')", () => setInterval("x" as any)],
  ["setInterval()", () => (setInterval as any)()],
  ["setImmediate(5)", () => setImmediate(5 as any)],
  ["setImmediate()", () => (setImmediate as any)()],
  ["value setTimeout(true)", () => (setTimeout as any)(true, 1)],
];
for (const [label, f] of cases) {
  try {
    f();
    console.log(label, "no throw");
  } catch (e: any) {
    console.log(label, "|", e.name, "|", e.code, "|", e.message, "|", e instanceof TypeError);
    console.log(" keys", Object.keys(e).join(","));
  }
}
setTimeout(() => console.log("a real timer still runs"), 1);

// a module only import() reaches initializes when that import is
// evaluated, after the code that requested it, while the program also
// names every built-in module tr implements in import() calls that
// never run; the expected output is Node's
function never(): Promise<any>[] {
  return [
    import("node:assert"),
    import("node:assert/strict"),
    import("node:child_process"),
    import("node:events"),
    import("node:fs"),
    import("node:fs/promises"),
    import("node:os"),
    import("node:path"),
    import("node:path/posix"),
    import("node:process"),
    import("node:stream"),
    import("node:stream/promises"),
    import("node:test"),
    import("node:url"),
    import("node:util"),
    import("node:util/types"),
  ];
}
const p = import("./a.js");
console.log("after-call", typeof never);
p.then((m: any) => console.log("loaded", m.x));

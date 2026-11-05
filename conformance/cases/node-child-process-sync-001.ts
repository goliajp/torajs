// node:child_process synchronous calls: exit codes and signals, both
// output streams past a pipe's capacity, input through stdin, PATH
// lookup, env and cwd, Buffer output, failures to start, and inherited
// stdout keeping its place among the program's own writes.
import { spawnSync, execFileSync, execSync } from "node:child_process";

const r1 = spawnSync("/bin/sh", ["-c", "echo out; echo err 1>&2; exit 3"], { encoding: "utf8" });
console.log(r1.status, r1.signal, JSON.stringify(r1.stdout), JSON.stringify(r1.stderr));
console.log(Object.keys(r1).join(","), typeof r1.pid, r1.pid > 0, r1.output.length, r1.output[0]);

console.log(JSON.stringify(execFileSync("printf", ["[%s]\\n", "a b", " c "], { encoding: "utf8" })));

const env = { FOO: "foo", BAR: "b r" };
console.log(JSON.stringify(execSync("echo \"$FOO|$BAR|$HOME\"", { env: env, encoding: "utf8" })));

const big = spawnSync(
  "/bin/sh",
  ["-c", "head -c 200000 /dev/zero | tr '\\0' a; head -c 200000 /dev/zero | tr '\\0' b 1>&2"],
  { encoding: "latin1" },
);
console.log(big.status, big.stdout.length, big.stderr.length, big.stdout[199999], big.stderr[0]);

const sig = spawnSync("/bin/sh", ["-c", "kill -TERM $$"], { encoding: "utf8" });
console.log(sig.status, sig.signal, JSON.stringify(sig.stdout));

const nf = spawnSync("no-such-program-for-tr-test", ["x"]);
const e = nf.error;
console.log(nf.pid, nf.status, nf.output, e.code, e.errno, e.syscall, e.path, JSON.stringify(e.spawnargs));
console.log(e.message);
console.log(Object.keys(e).join(","));

try {
  execSync("echo bad 1>&2; exit 4", { stdio: "pipe" });
} catch (err: any) {
  console.log(err.status, err.signal, err.message.split("\n")[0], JSON.stringify(err.stderr.toString()));
}

try {
  execFileSync("/bin/sh", ["-c", "kill -TERM $$"]);
} catch (err: any) {
  console.log(err.status, err.signal, err.message);
}

console.log(execFileSync("tr", ["a-z", "A-Z"], { input: "hello stdin", encoding: "utf8" }));
console.log(execFileSync("cat", [], { input: "x".repeat(100000) }).length);

const buf = execFileSync("printf", ["h\\303\\251"]);
console.log(buf.length, buf.toString(), buf.toString("latin1").length, buf.toString("hex"), buf instanceof Uint8Array);
console.log(spawnSync("/bin/sh", ["-c", "printf abc"]).stdout.toString());

process.stdout.write("before inherit\n");
const inh = spawnSync("/bin/sh", ["-c", "echo from child"], { stdio: "inherit" });
console.log("after inherit", inh.status, inh.stdout, JSON.stringify(inh.output));

console.log(JSON.stringify(execSync("pwd", { cwd: "/", encoding: "utf8" })));
const badCwd = spawnSync("/bin/sh", ["-c", "true"], { cwd: "/no/such/dir/for/tr" });
console.log(badCwd.error.code, badCwd.error.message);
console.log(Object.keys(badCwd.error).join(","));

process.env.TR_CP_PROBE = "set in the parent";
console.log(execSync("echo \"$TR_CP_PROBE\"", { encoding: "utf8" }).trim());
console.log(spawnSync("cat", { input: "options in place of args", encoding: "utf8" }).stdout);

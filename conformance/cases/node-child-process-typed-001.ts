// node:child_process results carry their declared types: the status,
// signal, pid, outputs and error of a spawnSync read into typed
// bindings, the argument list typed string[], the options in its place,
// and a directory along PATH passed over for the program after it.
import { spawnSync, execFileSync, execSync } from "node:child_process";
import type { SpawnSyncReturns } from "node:child_process";

const r: SpawnSyncReturns = spawnSync("/bin/sh", ["-c", "printf five; exit 5"], { encoding: "utf8" });
const status: number | null = r.status;
const signal: string | null = r.signal;
const pid: number = r.pid;
console.log(status, signal, pid > 0, r.stdout, r.error === undefined);

const args: string[] = ["-c", "printf typed"];
const out = execFileSync("/bin/sh", args, { encoding: "utf8" });
const len: number = out === null ? -1 : out.length;
console.log(len, out);

const killed = spawnSync("/bin/sh", ["-c", "kill -KILL $$"]);
const killedBy: string | null = killed.signal;
const killedStatus: number | null = killed.status;
console.log(killedStatus, killedBy);

const missing = spawnSync("no-such-program-for-tr-typed-test");
const err: Error | undefined = missing.error;
console.log(err === undefined ? "none" : err.message, missing.output, missing.stdout);

const viaOptions = spawnSync("cat", { input: "options in place of args", encoding: "utf8" });
console.log(viaOptions.stdout, viaOptions.status);

const bytes = spawnSync("/bin/sh", ["-c", "printf ab"]).stdout;
console.log(bytes === null || bytes === undefined ? -1 : bytes.length, typeof bytes);

const dir = execSync("mktemp -d /tmp/tr-cp-typed.XXXXXX", { encoding: "utf8" }).trim();
execSync("mkdir " + dir + "/true");
const pathRun = spawnSync("true", [], { env: { PATH: dir + ":/usr/bin:/bin" } });
console.log(pathRun.status, pathRun.error === undefined);
execSync("rm -rf " + dir);

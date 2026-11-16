// node:os: values that vary by machine are checked by type and relation
// only
import * as os from "node:os";

const win = process.platform === "win32";

console.log(JSON.stringify(os.EOL), os.devNull, os.endianness());
console.log(os.platform() === process.platform);
console.log(os.type() === "Darwin" || os.type() === "Linux" || os.type() === "Windows_NT");
console.log((os.platform() === "darwin") === (os.type() === "Darwin"));
console.log(os.arch() === "arm64" || os.arch() === "x64");
console.log(typeof os.release(), os.release().length > 0, /^\d+\.\d+/.test(os.release()));
console.log(typeof os.version(), os.version().length > 0);
console.log(typeof os.machine(), os.machine().length > 0);

const host = os.hostname();
console.log(typeof host === "string" && host.length > 0);
console.log(os.homedir() === (win ? process.env.USERPROFILE : process.env.HOME));

const tmp = os.tmpdir();
console.log(typeof tmp, tmp.length > 0, tmp === "/" || !tmp.endsWith("/"));
const envTmp = process.env.TMPDIR || process.env.TMP || process.env.TEMP || "/tmp";
console.log(tmp === envTmp || tmp + "/" === envTmp);

const total = os.totalmem();
const free = os.freemem();
console.log(typeof total, total > 0, free > 0, free <= total, Number.isInteger(total));
console.log(typeof os.uptime(), os.uptime() > 0);

const load = os.loadavg();
console.log(Array.isArray(load), load.length, load.every((l) => typeof l === "number" && l >= 0));

const cpus = os.cpus();
console.log(Array.isArray(cpus), cpus.length > 0, os.availableParallelism() >= 1);
const c = cpus[0];
console.log(typeof c.model, c.model.length > 0, typeof c.speed, c.speed >= 0);
console.log(typeof c.times.user, typeof c.times.nice, typeof c.times.sys, typeof c.times.idle, typeof c.times.irq);
console.log(cpus.every((x) => x.model === cpus[0].model || x.model.length > 0));
console.log(c.times.user + c.times.idle > 0, cpus.every((x) => Number.isInteger(x.times.sys) && x.times.irq >= 0));
console.log(cpus.length >= os.availableParallelism(), Number.isInteger(os.availableParallelism()));

const u = os.userInfo();
console.log(typeof u.uid, typeof u.gid, u.uid >= 0, u.gid >= 0);
const userEnv = win ? process.env.USERNAME : process.env.USER;
console.log(u.username.length > 0, u.username === userEnv || userEnv === undefined);
console.log(
  win ? /^[A-Za-z]:\\/.test(u.homedir) : u.homedir.startsWith("/"),
  win ? u.shell === null : u.shell.startsWith("/"),
);

const sig = os.constants.signals;
console.log(sig.SIGHUP, sig.SIGINT, sig.SIGQUIT, sig.SIGKILL, sig.SIGTERM, sig.SIGABRT, sig.SIGPIPE);
console.log(
  win
    ? sig.SIGUSR1 === undefined && sig.SIGBREAK === 21
    : os.platform() === "darwin"
      ? sig.SIGUSR1 === 30 && sig.SIGCHLD === 20
      : sig.SIGUSR1 === 10 && sig.SIGCHLD === 17,
);
const pri = os.constants.priority;
console.log(pri.PRIORITY_LOW, pri.PRIORITY_NORMAL, pri.PRIORITY_HIGHEST);

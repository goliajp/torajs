// the fractional numbers node:os answers keep their value through an
// array slot, a binding and a direct argument
import os from "node:os";
import { loadavg, uptime } from "node:os";

const v = loadavg();
console.log(v.length, v.every((x) => x >= 0 && x < 1e6));
console.log(os.loadavg().every((x) => x >= 0 && x < 1e6));
console.log(loadavg()[2] < 1e6, Number.isFinite(os.loadavg()[1]));
const up: number = uptime();
console.log(up > 0 && up < 1e9, os.uptime() < 1e9);
const scaled = [os.freemem() / os.totalmem(), os.loadavg()[0] / 1e9];
console.log(scaled.every((x) => x >= 0 && x <= 1));

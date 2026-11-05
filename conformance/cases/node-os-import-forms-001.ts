// the three import forms of node:os, and the bare "os" specifier
import os from "node:os";
import * as ns from "os";
import { EOL, cpus, platform, type, userInfo } from "node:os";

console.log(JSON.stringify(EOL), EOL === os.EOL, ns.EOL === EOL);
console.log(platform() === os.platform(), ns.platform() === platform());
console.log(type() === os.type(), ns.type() === type());
console.log(cpus().length === os.cpus().length);
console.log(userInfo().uid === os.userInfo().uid);
console.log(typeof os.hostname, typeof ns.tmpdir);
const f = os.homedir;
console.log(f() === ns.homedir());
console.log(ns.default.release() === os.release());

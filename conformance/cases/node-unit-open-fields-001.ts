// subclasses of the module's classes that add many fields are built,
// used through the module's methods and released in a loop, and the
// program keeps running with the right values afterwards
import { EventEmitter } from "node:events";
import { Readable } from "node:stream";

class Wide extends EventEmitter {
  a = 1;
  b = 2;
  c = 3;
  d = 4;
  e = 5;
  f = 6;
  g = 7;
  h = 8;
  i = "nine";
  j: number[] = [10];
  sum(): number {
    return this.a + this.b + this.c + this.d + this.e + this.f + this.g + this.h + this.i.length + this.j[0];
  }
}

class WideReadable extends Readable {
  p1 = 1;
  p2 = 2;
  p3 = 3;
  p4 = 4;
  p5 = 5;
  p6 = 6;
  p7 = 7;
  p8 = 8;
  p9 = "x";
}

let total = 0;
for (let n = 0; n < 2000; n++) {
  const w = new Wide();
  w.on("x", (v: number): void => {
    total += v;
  });
  w.emit("x", w.sum());
}
let held: Wide[] = [];
for (let n = 0; n < 100; n++) held.push(new Wide());
console.log(held.length, held[99].sum());
held = [];
let fields = 0;
for (let n = 0; n < 500; n++) {
  const r = new WideReadable({ read(): void {} });
  fields += r.p1 + r.p8 + r.p9.length;
}
console.log(total, fields, held.length);
const last = new Wide();
last.j.push(11);
console.log(last.sum(), last.j.join(","), last.listenerCount("x"));

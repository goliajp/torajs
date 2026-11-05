// emitting 'error' with no listener throws: an Error as itself, any
// other value wrapped in an Error that keeps it as `context`; with a
// listener nothing is thrown; errorMonitor sees the error first
import { EventEmitter, errorMonitor } from "node:events";

const e = new EventEmitter();
const boom = new TypeError("boom");
try {
  e.emit("error", boom);
  console.log("not thrown");
} catch (x: any) {
  console.log(x === boom, x.message);
}

const values: any[] = ["text", "it's", 42, -0, undefined, null, true, { a: 1, b: "s" }, [1, "two"], Symbol("s"), 5n];
for (const v of values) {
  try {
    e.emit("error", v);
  } catch (x: any) {
    console.log(x instanceof Error, x.message, x.code, x.context === v);
  }
}
try {
  e.emit("error");
} catch (x: any) {
  console.log(x.message, x.code);
}

const seen: string[] = [];
e.on(errorMonitor, (err: any): void => {
  seen.push("monitor " + err.message);
});
try {
  e.emit("error", new Error("watched"));
} catch (x: any) {
  seen.push("thrown " + x.message);
}
e.on("error", (err: any): void => {
  seen.push("handled " + err.message);
});
console.log(e.emit("error", new Error("caught")));
console.log(seen.join(" | "));
console.log(EventEmitter.errorMonitor === errorMonitor, typeof errorMonitor);

// a listener that is not a function is a TypeError
const bad: any[] = [5, "s", null, undefined, {}];
for (const v of bad) {
  try {
    e.on("x", v);
  } catch (x: any) {
    console.log(x.name, x.code, x.message);
  }
}

// the listener limit
console.log(EventEmitter.defaultMaxListeners, e.getMaxListeners());
console.log(e.setMaxListeners(3) === e, e.getMaxListeners());
e.setMaxListeners(0);
console.log(e.getMaxListeners());
for (const n of [-1, NaN, "3"] as any[]) {
  try {
    e.setMaxListeners(n);
  } catch (x: any) {
    console.log(x.name, x.code, x.message);
  }
}
const fresh = new EventEmitter();
EventEmitter.defaultMaxListeners = 4;
console.log(fresh.getMaxListeners(), e.getMaxListeners());
EventEmitter.defaultMaxListeners = 10;
console.log(fresh.getMaxListeners());

// the defaultMaxListeners setter checks its value as setMaxListeners does
for (const n of [-1, NaN, "3", null] as any[]) {
  try {
    EventEmitter.defaultMaxListeners = n;
    console.log("set", EventEmitter.defaultMaxListeners);
  } catch (x: any) {
    console.log(x.name, x.code, x.message);
  }
}
EventEmitter.defaultMaxListeners = Infinity;
console.log(fresh.getMaxListeners());
EventEmitter.defaultMaxListeners = 10;

// the coded errors print as `Name [CODE]: message`
try {
  e.on("x", 5 as any);
} catch (x: any) {
  console.log(String(x));
}
try {
  e.setMaxListeners(-1);
} catch (x: any) {
  console.log(String(x), x instanceof RangeError);
}
try {
  new EventEmitter().emit("error", 5);
} catch (x: any) {
  console.log(String(x), x.toString(), x instanceof Error);
}

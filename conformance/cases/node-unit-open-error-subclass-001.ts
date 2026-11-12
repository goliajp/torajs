// emitting "error" with no listener throws the argument itself when it
// is an Error, and an instance of the program's own Error subclass is
// one; anything else is wrapped as ERR_UNHANDLED_ERROR
import { EventEmitter } from "node:events";

class MyErr extends Error {
  detail: number;
  constructor(m: string, detail: number) {
    super(m);
    this.name = "MyErr";
    this.detail = detail;
  }
}

class Quiet extends EventEmitter {}

const emitters: EventEmitter[] = [new EventEmitter(), new Quiet()];
for (const e of emitters) {
  try {
    e.emit("error", new MyErr("bad", 7));
  } catch (x) {
    const err = x as any;
    console.log(x instanceof MyErr, x instanceof Error, err.name, err.message, err.detail, err.code);
  }
}
try {
  new Quiet().emit("error", "plain");
} catch (x) {
  const err = x as any;
  console.log(x instanceof MyErr, x instanceof Error, err.code, err.context);
}

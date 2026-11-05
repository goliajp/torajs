// a class extending EventEmitter keeps its own fields and methods and
// emits through `this`; listeners see the subclass instance as `this`
import { EventEmitter } from "node:events";
import Base from "events";

class Command extends EventEmitter {
  name: string;
  options: string[] = [];
  constructor(name: string) {
    super();
    this.name = name;
  }
  option(flag: string): this {
    this.options.push(flag);
    this.emit("option:" + flag, flag);
    return this;
  }
  parse(args: string[]): void {
    for (const a of args) {
      if (!this.emit("arg", a)) console.log("unhandled", a);
    }
    this.emit("done", this.name, args.length);
  }
}

const cmd = new Command("build");
function onArg(this: any, a: string): void {
  console.log("arg", a, this === cmd, this instanceof Command, this instanceof EventEmitter);
}
cmd.once("arg", onArg);
cmd.on("done", (name: string, n: number): void => {
  console.log("done", name, n);
});
cmd.on("option:-v", (f: string): void => {
  console.log("option", f);
});
cmd.option("-v").option("-q").parse(["x", "y"]);
console.log(cmd.options.join(","), cmd.listenerCount("done"), cmd.eventNames());
console.log(cmd instanceof EventEmitter, cmd.getMaxListeners());

// the default export as a base class
class Counter extends Base {
  count = 0;
  inc() {
    this.count++;
    this.emit("change", this.count);
  }
}
const c = new Counter();
let total = 0;
c.on("change", (n: number): void => {
  total += n;
});
c.inc();
c.inc();
c.inc();
console.log(c.count, total, c instanceof Base, c instanceof EventEmitter);

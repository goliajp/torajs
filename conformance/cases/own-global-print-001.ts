// A built-in stream and a built-in event print under the global name
// beside a module's own class of that name, which prints under its own.
import { inspect } from "node:util";
class ReadableStream {
  mine = 1;
}
class Event {
  mine = 1;
}
const head = (x: any): string => inspect(x).split(" ")[0];
const r: any = new CompressionStream("gzip").readable;
console.log(head(r), String(r));
const G: any = globalThis.Event;
const e: any = new G("x");
console.log(head(e), String(e));
console.log(head(new ReadableStream()), head(new Event()));

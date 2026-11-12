// a class outside Stream's hierarchy with every member of Stream: an
// instance of it held by a Stream-typed receiver runs its own destroy,
// though no class below Stream overrides destroy
import { EventEmitter } from "node:events";
import { Readable, Stream } from "node:stream";

class Fake extends EventEmitter {
  log: string[] = [];
  __rstate(): any {
    return null;
  }
  __wstate(): any {
    return null;
  }
  __writeChunk(chunk: any, encoding: any, cb: (err?: any) => void): void {
    this.log.push("chunk");
  }
  __finalCall(cb: (err?: any) => void): void {
    this.log.push("final");
  }
  _destroy(err: any, cb: (err?: any) => void): void {
    this.log.push("_destroy");
  }
  destroy(err?: any, cb?: (err?: any) => void): this {
    this.log.push("destroy " + String(err));
    return this;
  }
}

function stop(s: Stream, name: string): void {
  s.on("close", (): void => console.log("closed", name));
  s.destroy();
}

stop(new Readable({ read(): void {} }), "readable");
const fake = new Fake();
stop(fake, "fake");
console.log(fake.log.join(", "));

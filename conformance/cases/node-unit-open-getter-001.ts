// a subclass overriding a Readable getter answers through a receiver
// typed as Readable, and an instance without the override still reads
// the module's own getter
import { Readable } from "node:stream";

class Fixed extends Readable {
  get readableHighWaterMark(): number {
    return 7;
  }
  get readableObjectMode(): boolean {
    return true;
  }
}

function describe(r: Readable): string {
  return r.readableHighWaterMark + "/" + r.readableObjectMode + "/" + r.readable;
}

const f = new Fixed({ read(): void {}, highWaterMark: 3 });
const plain = new Readable({ read(): void {}, highWaterMark: 3 });
console.log(describe(f));
console.log(describe(plain));
console.log(f.readableHighWaterMark, plain.readableHighWaterMark);
const rs: Readable[] = [plain, f];
for (const r of rs) console.log(r instanceof Fixed, r.readableObjectMode);

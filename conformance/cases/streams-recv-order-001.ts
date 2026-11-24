// getReader: the receiver is checked before `options` is converted
function noisy(label: string, key: string, value: any): any {
  const o: any = {};
  Object.defineProperty(o, key, {
    get(): any {
      console.log("read", label, key);
      return value;
    },
  });
  return o;
}

function tryGet(label: string, recv: any, value: any): void {
  try {
    const v: any = Reflect.apply(ReadableStream.prototype.getReader, recv, [noisy(label, "mode", value)]);
    console.log(label, "returned", v instanceof ReadableStreamDefaultReader);
  } catch (e: any) {
    console.log(label, "sync", e instanceof TypeError);
  }
}

tryGet("object", {}, undefined);
tryGet("number", 5, undefined);
tryGet("null", null, undefined);
tryGet("undefined", undefined, undefined);
tryGet("writable", new WritableStream(), undefined);
tryGet("created", Object.create(ReadableStream.prototype), undefined);
tryGet("own", new ReadableStream(), undefined);
const locked = new ReadableStream();
locked.getReader();
tryGet("locked", locked, undefined);
tryGet("locked-bad-mode", locked, "bogus");
class My extends ReadableStream {}
tryGet("subclass", new My(), undefined);

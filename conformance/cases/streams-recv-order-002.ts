// pipeTo / pipeThrough: the receiver is checked before any argument is read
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

async function settle(name: string, thunk: any): Promise<void> {
  let p: any = undefined;
  try {
    p = thunk();
  } catch (e: any) {
    console.log(name, "sync", e instanceof TypeError);
    return;
  }
  const isP = p instanceof Promise;
  try {
    await p;
    console.log(name, isP, "fulfilled");
  } catch (e: any) {
    console.log(name, isP, "rejected", e instanceof TypeError);
  }
}

async function main(): Promise<void> {
  const recvs: any[] = [{}, 5, new WritableStream()];
  const names: string[] = ["object", "number", "writable"];
  for (let k = 0; k < recvs.length; k++) {
    const dest = new WritableStream();
    await settle("pipeTo " + names[k], (): any =>
      Reflect.apply(ReadableStream.prototype.pipeTo, recvs[k], [dest, noisy("pipeTo " + names[k], "preventClose", false)]),
    );
  }
  for (let k = 0; k < recvs.length; k++) {
    const pair = new TransformStream();
    const t: any = noisy("pipeThrough " + names[k], "readable", pair.readable);
    t.writable = pair.writable;
    await settle("pipeThrough " + names[k], (): any => Reflect.apply(ReadableStream.prototype.pipeThrough, recvs[k], [t]));
  }
}
main();

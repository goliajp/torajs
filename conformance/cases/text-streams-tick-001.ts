// The microtask turns at which a TextEncoderStream's and a
// TextDecoderStream's writes, reads and close settle, counted by a chain
// of promise jobs.
const log: string[] = [];
let tick = 0;
let ticking = true;
function spin(): void {
  if (!ticking || tick > 300) {
    return;
  }
  tick++;
  Promise.resolve().then(spin);
}
async function enc(): Promise<void> {
  const ts = new TextEncoderStream();
  const w = ts.writable.getWriter();
  const r = ts.readable.getReader();
  tick = 0;
  Promise.resolve().then(spin);
  w.write("ab").then((): void => {
    log.push("e-w1@" + tick);
  });
  w.write("\uD83D").then((): void => {
    log.push("e-w2@" + tick);
  });
  w.close().then((): void => {
    log.push("e-close@" + tick);
  });
  for (;;) {
    const x = await r.read();
    log.push("e-read " + (x.done ? "done" : x.value.length) + "@" + tick);
    if (x.done) {
      break;
    }
  }
  w.closed.then((): void => {
    log.push("e-closed@" + tick);
  });
  await w.closed;
  ticking = false;
  await new Promise<void>((res: () => void): void => {
    setTimeout(res, 0);
  });
}
async function dec(): Promise<void> {
  const ts = new TextDecoderStream();
  const w = ts.writable.getWriter();
  const r = ts.readable.getReader();
  tick = 0;
  Promise.resolve().then(spin);
  r.read().then((x: any): void => {
    log.push("d-read0 " + x.value + "@" + tick);
  });
  w.write(new Uint8Array([0x61, 0xe2])).then((): void => {
    log.push("d-w1@" + tick);
  });
  w.write(new Uint8Array([0x82, 0xac])).then((): void => {
    log.push("d-w2@" + tick);
  });
  w.write(new Uint8Array([0xe2])).then((): void => {
    log.push("d-w3@" + tick);
  });
  w.close().then((): void => {
    log.push("d-close@" + tick);
  });
  for (;;) {
    const x = await r.read();
    log.push("d-read " + (x.done ? "done" : x.value) + "@" + tick);
    if (x.done) {
      break;
    }
  }
  await w.closed;
  ticking = false;
  await new Promise<void>((res: () => void): void => {
    setTimeout(res, 0);
  });
}
async function main(): Promise<void> {
  await enc();
  ticking = true;
  await dec();
  for (const l of log) {
    console.log(l);
  }
}
main();

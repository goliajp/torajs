// A program that declares its own TransformStream and
// TransformStreamDefaultController classes keeps them, and still gets a
// working CompressionStream: it is set up over the hidden transform
// classes.
class TransformStream {
  label: string = "own transform";
}
class TransformStreamDefaultController {
  constructor() {
    console.log("own controller constructed");
  }
}
async function main(): Promise<void> {
  console.log(new TransformStream().label);
  const cs = new CompressionStream("gzip");
  const w = cs.writable.getWriter();
  const r = cs.readable.getReader();
  w.write(new Uint8Array([104, 105]));
  w.close();
  const outs: Uint8Array[] = [];
  for (;;) {
    const a = await r.read();
    if (a.done) {
      break;
    }
    outs.push(a.value);
  }
  console.log("gzip", outs.length > 0, outs[0][0].toString(16), outs[0][1].toString(16));
  console.log(new TransformStreamDefaultController() instanceof TransformStreamDefaultController);
}
main();

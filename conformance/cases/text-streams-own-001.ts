// A program that declares its own TransformStream and
// TransformStreamDefaultController classes still gets working text
// streams: they are set up over the hidden transform classes.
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
  const e = new TextEncoderStream();
  const w = e.writable.getWriter();
  const r = e.readable.getReader();
  w.write("hi");
  w.close();
  const a = await r.read();
  console.log("enc", Array.from(a.value as Uint8Array).join(","), (await r.read()).done);
  const d = new TextDecoderStream();
  const dw = d.writable.getWriter();
  const dr = d.readable.getReader();
  dw.write(new Uint8Array([0x68, 0x69]));
  dw.close();
  const b = await dr.read();
  console.log("dec", b.value, (await dr.read()).done);
  console.log(new TransformStreamDefaultController() instanceof TransformStreamDefaultController);
}
main();

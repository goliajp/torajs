// annotations naming TransformStream with two, one or no type
// arguments, and TransformStreamDefaultController with one
function lens(): TransformStream<string, number> {
  return new TransformStream<string, number>({
    transform(chunk: string, c: TransformStreamDefaultController<number>) { c.enqueue(chunk.length); },
  });
}
const t: TransformStream = lens();
const ts2: TransformStream<string> = new TransformStream();
const w: WritableStreamDefaultWriter<string> = t.writable.getWriter();
const r: ReadableStreamDefaultReader<number> = t.readable.getReader();
w.write("abc");
w.write("de");
r.read().then((v: any) => console.log(v.value, typeof v.value));
r.read().then((v: any) => console.log(v.value, ts2.readable.locked));

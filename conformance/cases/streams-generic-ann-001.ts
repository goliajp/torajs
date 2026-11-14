// The stream classes as the type annotations a program writes for them,
// each with its type argument (lib.dom declares the reader, the
// controller and the writer generic as well as the streams), and a
// chunk of another type than the annotation's, which is kept as it is.
// The streams reach the function as arguments: a top-level binding of
// a generic class instance read from a named function is a separate
// open defect.
const rs = new ReadableStream<string>({
  start(controller: ReadableStreamDefaultController<string>): void {
    controller.enqueue("a");
    controller.enqueue("b");
    controller.close();
  },
});
const reader: ReadableStreamDefaultReader<string> = rs.getReader();
const typed: ReadableStream<string> = rs;
console.log(typed.locked);

const odd = new ReadableStream<number>({
  start(c: any): void {
    c.enqueue("s");
    c.close();
  },
});

const seen: string[] = [];
const ws = new WritableStream<string>({
  write(chunk: string): void {
    seen.push(chunk);
  },
});
const writer: WritableStreamDefaultWriter<string> = ws.getWriter();

async function main(
  reader: ReadableStreamDefaultReader<string>,
  odd: ReadableStream<number>,
  writer: WritableStreamDefaultWriter<string>,
): Promise<void> {
  const first = await reader.read();
  const second = await reader.read();
  const end = await reader.read();
  console.log(first.value, second.value, end.done);
  const r = await odd.getReader().read();
  console.log(typeof r.value, r.value);
  await writer.write("x");
  await writer.write("y");
  await writer.close();
  console.log(seen.join(","));
}
main(reader, odd, writer);

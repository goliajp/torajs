// The program's own TransformStream class beside a compression stream.
class TransformStream {
  tag = "own";
}
const t: TransformStream = new TransformStream();
const c = new CompressionStream("gzip");
console.log(t.tag, typeof c.readable);

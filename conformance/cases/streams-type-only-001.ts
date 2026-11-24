// A stream class named only in a type position is the global class.
let r: ReadableStream | null = null;
let w: WritableStream<string> | null = null;
let t: TransformStream<string, number> | null = null;
function side(x: ReadableStreamDefaultReader | undefined): boolean {
  return x === undefined;
}
console.log(r === null, w === null, t === null, side(undefined));

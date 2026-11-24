// The other stream class names, each only in a type position: an
// object type, an interface, class fields, a return type and a cast.
type Pair = { r: ReadableStreamDefaultController | null; w: WritableStreamDefaultWriter | null };
interface Holder {
  c: TransformStreamDefaultController | null;
}
class Box {
  s: WritableStreamDefaultController | null = null;
  q: CountQueuingStrategy | null = null;
}
function none(): ByteLengthQueuingStrategy | null {
  return null;
}
const p: Pair = { r: null, w: null };
const h: Holder = { c: null };
const e = null as TextEncoderStream | null;
const d = null as TextDecoderStream | null;
console.log(
  p.r === null,
  p.w === null,
  h.c === null,
  new Box().s === null,
  new Box().q === null,
  none() === null,
  e === null,
  d === null,
);

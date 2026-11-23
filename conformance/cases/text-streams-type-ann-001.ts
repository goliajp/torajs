// TransformStream as a parameter type beside a text encoder stream.
function keep(x: TransformStream | null): boolean {
  return x === null;
}
const e = new TextEncoderStream();
console.log(keep(null), typeof e.writable);

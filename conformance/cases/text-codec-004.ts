// The attributes of TextEncoder / TextDecoder are prototype getters
// (WebIDL §3.7.6) and the class string a prototype data property
// (§3.7.3); an options argument converts as a dictionary.
const enc = new TextEncoder();
const dec = new TextDecoder("utf-8", { fatal: true });
console.log(Object.getOwnPropertyNames(enc), Object.getOwnPropertyNames(dec));
console.log(Object.keys(dec), JSON.stringify(dec), JSON.stringify(enc));
for (const n of ["encoding", "fatal", "ignoreBOM"]) {
  const d = Object.getOwnPropertyDescriptor(TextDecoder.prototype, n)!;
  console.log(n, TextDecoder.prototype.hasOwnProperty(n), typeof d.get, d.set, d.enumerable);
}
console.log(TextEncoder.prototype.hasOwnProperty("encoding"), dec.fatal, dec.ignoreBOM);
console.log(Object.prototype.toString.call(new TextEncoder()));
console.log(Object.prototype.toString.call(dec), String(TextDecoder.prototype));
console.log(JSON.stringify(Object.getOwnPropertyDescriptor(TextEncoder.prototype, Symbol.toStringTag)));
console.log(JSON.stringify(Object.getOwnPropertyDescriptor(TextDecoder.prototype, Symbol.toStringTag)));

// a subclass's getter overrides the attribute
class Latin extends TextDecoder {
  get encoding(): string {
    return "sub";
  }
}
const sub = new Latin();
console.log(sub.encoding, sub.fatal, sub instanceof TextDecoder);
console.log(sub.decode(new Uint8Array([0x6f, 0x6b])));

// the getter checks its receiver
const fatalGet: any = Object.getOwnPropertyDescriptor(TextDecoder.prototype, "fatal")!.get;
try {
  fatalGet.call({});
  console.log("no throw");
} catch (e: any) {
  console.log(e instanceof TypeError);
}

// a primitive options argument is a TypeError, before the label is
// looked at; null and undefined are an empty dictionary
for (const o of [1, "x", true]) {
  try {
    new TextDecoder("utf-8", o as any);
    console.log("no throw");
  } catch (e: any) {
    console.log(e instanceof TypeError);
  }
}
try {
  new TextDecoder("foo", 1 as any);
} catch (e: any) {
  console.log(e instanceof TypeError, e instanceof RangeError);
}
console.log(new TextDecoder("utf-8", null as any).fatal, new TextDecoder("utf-8", undefined).fatal);
console.log(new TextDecoder("utf-8", (() => 0) as any).fatal);

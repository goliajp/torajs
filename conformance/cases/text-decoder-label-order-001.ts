// A TextDecoder converts its label before it reads its options, and
// converts it once (WebIDL converts the arguments in order, then a
// dictionary's members in their sorted order).
const seen: string[] = [];
const label: any = {
  toString(): string {
    seen.push("label");
    return "utf-8";
  },
};
const options: any = {
  get fatal(): boolean {
    seen.push("fatal");
    return true;
  },
  get ignoreBOM(): boolean {
    seen.push("ignoreBOM");
    return false;
  },
};
const d = new TextDecoder(label, options);
console.log(seen.join(" / "), d.encoding, d.fatal, d.ignoreBOM);

try {
  new TextDecoder(Symbol("x") as any);
  console.log("no error");
} catch (e: any) {
  console.log("symbol", e.name);
}

const l16: any = {
  toString(): string {
    return "utf-16le";
  },
};
const d16 = new TextDecoder(l16);
console.log(d16.encoding, d16.decode(new Uint8Array([0x61, 0, 0x62, 0])));

const n: any = 8;
try {
  new TextDecoder(n);
  console.log("no error");
} catch (e: any) {
  console.log("eight", e.name);
}
console.log(new TextDecoder(undefined).encoding);

// a label that is not an encoding is rejected after the options are read
const order: string[] = [];
try {
  new TextDecoder(
    {
      toString(): string {
        order.push("label");
        return "nope";
      },
    } as any,
    {
      get fatal(): boolean {
        order.push("fatal");
        return false;
      },
    },
  );
} catch (e: any) {
  console.log(order.join(" / "), e.name);
}

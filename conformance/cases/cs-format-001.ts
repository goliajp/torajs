// The CompressionStream format converts with ToString and must be a
// supported value of the CompressionFormat enumeration; anything else is
// a TypeError, and a Symbol fails the ToString itself with a TypeError.
// "brotli" is in the enumeration but not supported here, which the
// standard answers with a TypeError too; bun compresses it. "zstd" is not
// in the enumeration, so its conversion fails; bun accepts it. The
// expected output is the specification's.
const C: any = CompressionStream;
function report(label: string, f: () => void): void {
  try {
    f();
    console.log(label, "ok");
  } catch (e: any) {
    console.log(label, e.constructor.name);
  }
}
for (const f of ["deflate", "deflate-raw", "gzip"]) {
  report(f, () => new C(f));
}
report("object", () => new C({ toString: (): string => "gzip" }));
report("brotli", () => new C("brotli"));
report("zstd", () => new C("zstd"));
report("upper", () => new C("GZIP"));
report("spaced", () => new C(" gzip"));
report("empty", () => new C(""));
report("raw", () => new C("raw"));
report("missing", () => new C());
report("undefined", () => new C(undefined));
report("null", () => new C(null));
report("number", () => new C(1));
report("symbol", () => new C(Symbol("gzip")));

// A field is DefineField on the builtin instance: it runs the builtin's
// own [[DefineOwnProperty]] (Array indices, String length, TypedArray
// indices) and shadows an inherited accessor.
class M extends Map<number, number> {
  size = 5;
}
const m = new M([[1, 1]]);
console.log(m.size, Object.keys(m).join(","), m.get(1));

function attempt(label: string, f: () => any) {
  try {
    console.log(label, "ok", f());
  } catch (e) {
    console.log(label, "throw", (e as any).constructor.name);
  }
}

class A1 extends Array<string> {
  length = 5;
}
attempt("array length", () => new A1().length);

class A2 extends Array<string> {
  0 = "z";
  tag = 1;
}
attempt("array index", () => {
  const a = new A2();
  return [a.length, a[0], Object.keys(a).join(",")].join(" ");
});

class S1 extends String {
  length = 1;
}
attempt("string length", () => new S1("abc").length);

class T1 extends Uint8Array {
  0 = 7;
}
attempt("u8 index", () => {
  const t = new T1(4);
  return [t[0], Object.keys(t).join(",")].join(" ");
});

class T2 extends Uint8Array {
  9 = 1;
}
attempt("u8 out of range", () => new T2(4).length);

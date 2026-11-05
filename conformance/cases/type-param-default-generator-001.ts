// a class declared in a generator body extends its parent with the
// parent's default, in every copy of that body
class P<T = number> {
  v!: T;
}

function* gen(start: any) {
  class D extends P {}
  const d = new D();
  d.v = 1;
  yield d.v + 1;
  yield start;
}

for (const x of gen(10)) {
  console.log(x);
}
const anyStart: any = "s";
for (const x of gen(anyStart)) {
  console.log(x);
}

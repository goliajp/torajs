// A method whose parameter is typed `undefined`, reached through an
// element of an `any[]` and called without that argument: the missing
// argument binds as `undefined`.
class W {
  m(x: undefined): string {
    return typeof x;
  }
}

class V {
  n: number = 2;
  m(x: undefined): string {
    return "v:" + typeof x + ":" + this.n;
  }
}

const ws: any[] = [new W(), new V()];
console.log(ws[0].m());
console.log(ws[1].m());

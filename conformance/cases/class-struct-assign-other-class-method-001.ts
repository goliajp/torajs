// An instance of one class held through another class's type keeps its
// own methods: the static type only says what the value looks like.
class P {
  x = 1;
  sum(): number {
    return this.x + 1;
  }
  local(): number {
    return 0;
  }
}
class N {
  x = 1;
  sum(): number {
    return this.x + 100;
  }
}

const nn: N = new P();
console.log(nn.sum());

function rd(v: N): number {
  return v.sum();
}
console.log(rd(new P()), rd(new N()));

function mk(flip: boolean): N {
  if (flip) return new P();
  return new N();
}
console.log(mk(true).sum(), mk(false).sum());

const arr: N[] = [new P(), new N(), new P()];
let total = 0;
for (const e of arr) {
  total += e.sum();
}
console.log(total, arr[0].sum(), arr[1].sum());

const own = new N();
own.x = 7;
console.log(own.sum());

const cast = new P() as N;
console.log(cast.sum());

class Holder {
  v: N = new N();
}
const h = new Holder();
h.v = new P();
console.log(h.v.sum());

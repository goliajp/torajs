class P {
  v: number = 1;
  get(): number {
    return this.v;
  }
}
class Q extends P {
  get(): number {
    return 2;
  }
}
const shelf: P[] = [new Q()];
const u: any = shelf;
u.push(42);
console.log(shelf[0].get());
try {
  console.log(shelf[1].get());
} catch (e) {
  console.log("threw", e instanceof TypeError);
}

// An instance of another class held in an object literal field of a
// class type runs the body of the class it was made from.
class N {
  x = 1;
  sum(): number {
    return this.x + 100;
  }
}
class P {
  x = 2;
  sum(): number {
    return this.x + 5;
  }
}
console.log("own", new N().sum());
const box: { n: N } = { n: new P() };
console.log("literal", box.n.sum());

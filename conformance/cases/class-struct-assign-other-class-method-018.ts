// An instance of another class unshifted into an array of a class
// type runs the body of the class it was made from.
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
const arr: N[] = [new N()];
arr.unshift(new P());
console.log("unshift", arr[0].sum(), arr[1].sum());

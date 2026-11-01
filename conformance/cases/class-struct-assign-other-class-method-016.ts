// An instance of another class pushed with others into an array of a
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
const arr: N[] = [];
arr.push(new N(), new P());
console.log("push", arr[0].sum(), arr[1].sum());

// a class method with a rest parameter, called on an instance of a
// class whose prototype the program writes: the call reaches the
// method by name and the rest parameter gets the tail as written
class Queue {
  add(first: number, ...rest: number[]): string {
    return first + ":" + rest.length + ":" + rest.join(",");
  }
}
const q = new Queue();
Reflect.defineProperty(Queue.prototype, "add", { enumerable: true });
console.log(q.add(1));
console.log(q.add(1, 2, 3));

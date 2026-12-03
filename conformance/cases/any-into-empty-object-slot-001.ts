// A value of type `any` written into slots annotated with the empty
// object type `{}` (a class field and an array element) crosses as the
// object it is, and reads back with its members.
class Box {
  v: {} = {};
}
const a: any = JSON.parse('{"x":1}');
const b = new Box();
b.v = a;
console.log(JSON.stringify(b.v));
const arr: {}[] = [a];
console.log(arr.length, JSON.stringify(arr));

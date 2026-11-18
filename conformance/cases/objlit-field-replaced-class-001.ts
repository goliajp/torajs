// A class instance's annotated object and array members keep their
// typed reads when an `any` holder elsewhere writes an object literal's
// member of the same name: whole-object readers of the instance (a
// spread, `Object.values`, a serializer) read its own slots.
class Box {
  f: { x: number } = { x: 1 };
  items: number[] = [1, 2];
}
const make = () => ({ f: { x: 0 }, items: [0] });
const loose: any = make();
loose.f = { y: 2 };
loose.items = ["s"];
const b = new Box();
console.log(JSON.stringify({ ...b }));
console.log(JSON.stringify(Object.values(b)));
console.log(JSON.stringify(b));
console.log(b.f.x + b.items[1]);
console.log(JSON.stringify(loose));

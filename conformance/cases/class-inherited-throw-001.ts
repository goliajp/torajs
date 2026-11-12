// a class that declares none of an overridden method runs its nearest
// declaring ancestor's body, and a throw from that body reaches the
// caller's handler, whatever the receiver is typed as
class Base {
  n = 0;
  fire(t: string): boolean {
    if (t === "error") throw new Error("unhandled " + t);
    return false;
  }
}
class Loud extends Base {
  fire(t: string): boolean {
    console.log("loud", t);
    return super.fire(t);
  }
}
class Quiet extends Base {}
class Quieter extends Quiet {}

try {
  new Quiet().fire("error");
  console.log("not thrown 1");
} catch (x) {
  console.log("caught 1", (x as Error).message);
}
const q = new Quieter();
try {
  q.fire("error");
  console.log("not thrown 2");
} catch (x) {
  console.log("caught 2", (x as Error).message);
}
const all: Base[] = [new Base(), new Loud(), new Quiet()];
for (const b of all) {
  try {
    console.log(b.fire("ok"));
    b.fire("error");
  } catch (x) {
    console.log("caught", (x as Error).message);
  }
}
console.log("end");

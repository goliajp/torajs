// a module's classes renamed apart from the importer's same-named ones
// keep their `declare` fields: the field still names the parent's slot
import { make } from "./class-field-declare-002-lib";
class B {
  z = 2;
}
class D extends B {
  w = 3;
}
const d = make();
console.log(d.x, d.y, Object.keys(d).join(","));
const own = new D();
console.log(own.z, own.w, Object.keys(own).join(","));

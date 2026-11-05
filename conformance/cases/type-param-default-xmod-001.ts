// the module's own `Box` and the imported module's generic `Box` are
// two classes: the renamed one keeps its type-parameter default
import { total } from "./type-param-default-xmod-001-lib";
class Box {
  tag = "main";
}
const m: Box = new Box();
console.log(total(), m.tag);

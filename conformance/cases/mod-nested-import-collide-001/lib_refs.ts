import { helper } from "./dep.ts";
export function refs() {
  const o = { helper };
  const t = helper;
  const outer = () => () => helper();
  function inner() {
    return helper();
  }
  return [o.helper(), typeof helper, t(), outer()(), inner(), helper.name].join(",");
}
export default helper;

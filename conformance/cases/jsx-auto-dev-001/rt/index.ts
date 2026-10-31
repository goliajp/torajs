// The import source's root: the classic `createElement` an element
// falls back to when its key follows a spread.
import { show } from "./jsx-dev-runtime";

export function createElement(type: any, props: any, ...children: any[]): string {
  return "createElement(" + [show(type), show(props), ...children.map(show)].join(", ") + ")";
}

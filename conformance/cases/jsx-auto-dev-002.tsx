/** @jsxImportSource ./jsx-auto-dev-001/rt */
// The automatic runtime in the entry file itself, borrowing the
// stand-in runtime of jsx-auto-dev-001. The module it imports lowers
// its own JSX the same way, so both files import `jsxDEV` and
// neither binding may shadow the other; a local named `_jsxDEV`
// keeps its value as well.
import { elements } from "./jsx-auto-dev-001/app.tsx";

function Row(props: any) {
  return props.n;
}

function list(n: number): string[] {
  const out: string[] = [];
  for (let i = 0; i < n; i++) out.push(<Row key={"r" + i} n={i} />);
  return out;
}

console.log(<main id="m">{list(2)}</main>);
console.log(<>{elements()[0]}</>);
function own(): string {
  const _jsxDEV = "mine";
  return _jsxDEV + " " + <i />;
}
console.log(own());

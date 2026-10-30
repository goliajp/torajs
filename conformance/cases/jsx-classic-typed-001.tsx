// @jsxRuntime classic
// @jsx el
// Classic JSX typed off the factory's signature: the element call
// is checked against `el` and the component's props type.
type Props = { [k: string]: string | number | boolean } | null;
type Node = { tag: string; props: Props; kids: (Node | string | number)[] };
function el(
  tag: string | ((p: { n: number }) => Node),
  props: Props,
  ...kids: (Node | string | number)[]
): Node {
  if (typeof tag === "string") return { tag, props, kids };
  return tag({ n: props === null ? 0 : (props.n as number) });
}
const Item = (props: { n: number }): Node => <li>{props.n * 2}</li>;
function show(n: Node | string | number): string {
  if (typeof n !== "object") return String(n);
  let a = "";
  if (n.props !== null) for (const k of Object.keys(n.props)) a += " " + k + "=" + n.props[k];
  return "<" + n.tag + a + ">" + n.kids.map(show).join("") + "</" + n.tag + ">";
}
const count: number = 3;
const root: Node = (
  <ol start={count} reversed>
    <Item n={4} />
    <li>last {count}</li>
  </ol>
);
console.log(show(root));
console.log(root.kids.length, root.tag.toUpperCase());

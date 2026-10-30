/** @jsxRuntime classic */
/** @jsx h */
/** @jsxFrag Frag */
// Classic JSX runtime with a user factory: an element is a call
// h(tag, props | null, ...children); a lowercase tag is a string, a
// capitalized tag is the component value, `<>` is the fragment factory.
interface VNode {
  tag: any;
  props: any;
  children: any[];
}
function h(tag: any, props: any, ...children: any[]): VNode {
  return { tag, props, children };
}
const Frag = "#frag";
function Item(props: any): VNode {
  return <li class="it">{props.n}</li>;
}
function render(c: any): string {
  if (c === null || c === undefined || typeof c === "boolean") return "";
  if (typeof c === "string" || typeof c === "number") return String(c);
  if (Array.isArray(c)) return c.map(render).join("");
  if (typeof c.tag === "function") return render(c.tag(c.props));
  if (c.tag === "#frag") return render(c.children);
  let attrs = "";
  if (c.props !== null) {
    for (const k of Object.keys(c.props)) attrs += " " + k + "=" + JSON.stringify(String(c.props[k]));
  }
  return "<" + c.tag + attrs + ">" + render(c.children) + "</" + c.tag + ">";
}
const extra = { id: "list", "data-k": 1 };
const ns = [1, 2];
const tree = (
  <ul {...extra} hidden title="a &amp; b">
    hello
    world {ns.length} items
    <Item n={7} />
    {ns.map((n) => <Item n={n} />)}
    <>
      <b>bold</b> tail
    </>
    <svg:rect xlink:href="u" />
    <my-elem />
  </ul>
);
console.log(render(tree));
console.log(render(<a> </a>) + "|" + render(<a>
</a>) + "|" + render(<a>  x  </a>));
console.log(JSON.stringify(<a>{}{/* c */}{...ns}{true}{null}</a>));
console.log(JSON.stringify(<a b={1} b={2} c="x&#65;y" />.props));

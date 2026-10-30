/** @jsxRuntime classic @jsx h.make @jsxFrag h.Frag */
// An imported `.tsx` module reads its own pragmas: here the factory
// and the fragment are members of an object.
export const h = {
  Frag: "frag",
  make(tag: any, props: any, ...kids: any[]): string {
    const a = props === null ? "" : Object.keys(props).map((k) => " " + k + "=" + props[k]).join("");
    return "<" + tag + a + ">" + kids.join("") + "</" + tag + ">";
  },
};
export function card(title: string, n: number): string {
  return (
    <>
      <h1 id={"t" + n}>{title}</h1>
      <p>{n} items</p>
    </>
  );
}

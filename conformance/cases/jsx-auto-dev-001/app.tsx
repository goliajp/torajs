/** @jsxImportSource ./rt */
// Without `@jsxRuntime classic` a file's JSX takes the automatic
// runtime in its development form: `jsxDEV` and `Fragment` come from
// `<source>/jsx-dev-runtime`, and an element whose key follows a
// spread falls back to `createElement` from `<source>`.

function A() {}
const ns = { b: { c: function C() {} } };
const xs = ["x1", "x2"];
const p = { q: 1 };

export function elements(): string[] {
  return [
    <div />,
    <div a="1" b={2} c />,
    <div>one</div>,
    <div>one{xs}</div>,
    <div>{...xs}</div>,
    <div>{xs}</div>,
    <div>{}two{/* none */}</div>,
    <A key="k" {...p} />,
    <A key={3} />,
    <A {...p} key="k" />,
    <A {...{ y: 2 }} key="k" />,
    <A {...{ y: 2 }} />,
    <A {...p} key="k">
      x{1}
      <i />
    </A>,
    <>
      a<b />
    </>,
    <></>,
    <ns:tag xlink:href="u" />,
    <ns.b.c />,
    <p>
      line one
      line two
    </p>,
    <A children="c">d</A>,
  ];
}

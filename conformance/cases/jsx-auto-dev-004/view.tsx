/** @jsxImportSource ./rt */
// An element hands the automatic runtime the `this` of its position
// as `self`: undefined at module top level and in a plain call, the
// receiver in a method, the class in a static method, the enclosing
// `this` in an arrow (none at top level), and the receiver in a
// generator method.

export class Card {
  tag: string;
  constructor(tag: string) {
    this.tag = tag;
  }
  render(): string {
    return <div />;
  }
  later(): () => string {
    return () => <span />;
  }
  *items(): Generator<string> {
    yield <li />;
  }
  static make(): string {
    return <b />;
  }
}

function plain(): string {
  return <p />;
}

const arrowTop = () => <nav />;

const lit = {
  tag: "lit",
  view(): string {
    return <em />;
  },
};

export function all(): string[] {
  const c = new Card("card");
  const other = { tag: "other", render: c.render };
  return [
    <main />,
    plain(),
    arrowTop(),
    c.render(),
    c.later()(),
    [...c.items()][0],
    Card.make(),
    lit.view(),
    other.render(),
  ];
}

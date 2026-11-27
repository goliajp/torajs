function h(x: number): number { return x / 2; }
function local() { const h = () => "L" + 1; return h(); }
function blockOut() { { const h = () => "B"; console.log(h()); } return h(4); }
function localNum() { const h = (s: string) => s.length; return h("abc"); }
function blockIn(c: boolean) { if (c) { const h = () => "I"; return h(); } return "o" + h(2); }
console.log(local(), typeof local(), blockOut(), typeof blockOut());
console.log(localNum(), typeof localNum(), blockIn(true), blockIn(false), h(9));

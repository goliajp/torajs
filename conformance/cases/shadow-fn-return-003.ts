function h(x: number): number { return x / 2; }
function a(h: () => number) { return h() + 1; }
function capture() { const h = () => "C"; const g = () => h(); return g(); }
function beforeDecl() { const k = () => h(); const h = () => "x"; return k(); }
function chain() { const h = () => "K"; const g = () => h(); const k = () => g(); return k(); }
console.log(capture(), typeof capture(), beforeDecl(), typeof beforeDecl(), a(() => 2));
console.log(chain(), typeof chain(), h(9));

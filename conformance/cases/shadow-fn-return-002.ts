function h(x: number): number { return x / 2; }
function paramAnn(h: () => string) { return h(); }
function paramUnann(h) { return h(); }
function localUnann() { const h = (n) => "n" + n; return h(3); }
function reassigned() { let h = () => "a"; h = () => "b"; return h(); }
console.log(paramAnn(() => "P"), typeof paramAnn(() => "P"), paramUnann(() => "Q"), typeof paramUnann(() => "Q"));
console.log(localUnann(), typeof localUnann(), reassigned(), typeof reassigned(), h(9));

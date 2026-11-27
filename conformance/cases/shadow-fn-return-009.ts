function h(): number { return 1; }
function f(x) { const h = () => "C"; const g = () => h(); const k = () => g; const z = () => x; z(); return k()(); }
console.log(f(5), typeof f(5), h());

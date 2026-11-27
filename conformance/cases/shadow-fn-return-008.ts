function h(): number { return 1; }
function f() { const h = () => "C"; const g = () => h(); const k = () => g; return k()(); }
console.log(f(), typeof f(), h());

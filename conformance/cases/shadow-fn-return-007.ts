function src() { return "s"; }
const x = "t";
const y = src();
function ret() { const g = () => x; return g(); }
function viaLet() { const g = () => { let v = y; return v; }; return g(); }
function a(x: number, y: number) { return x + y; }
function b() { let x = 5; let y = 6; return x * y; }
console.log(ret(), typeof ret(), ret() + "!", viaLet(), typeof viaLet(), viaLet() + "?");
console.log(a(1, 2), b());

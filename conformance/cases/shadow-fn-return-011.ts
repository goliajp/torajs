function h(): number { return 1; }
function a() { class h { v = 7 } return new h().v; }
function b() { class h { v = 7 } try { return (h as any)(); } catch (e) { return (e as any).name; } }
console.log(a(), b(), h());

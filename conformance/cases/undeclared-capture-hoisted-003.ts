const host = () => {
const s = { k: 1, f: function () { return String(s.k) + nope_self_a; } };
const rd = () => s.f();
return rd;
};
const rd = host();
try { console.log("val", String(rd())); } catch (e) { console.log("caught", (e as any).name, (e as any).message); }

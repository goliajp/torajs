function host() {
const g = () => o;
const o = { m: () => { nope_write_f = 1; return 1; } };
const rd = () => o.m();
return rd;
}
const rd = host();
try { console.log("val", String(rd())); } catch (e) { console.log("caught", (e as any).name, (e as any).message); }

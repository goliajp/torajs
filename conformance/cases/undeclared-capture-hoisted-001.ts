function host() {
const g = () => o;
const o = { m: () => nope_obj_f };
const rd = () => o.m();
return rd;
}
const rd = host();
try { console.log("val", String(rd())); } catch (e) { console.log("caught", (e as any).name, (e as any).message); }

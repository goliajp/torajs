const g = () => o;
const o: { m: () => any } = { m: () => nope_ann_m };
const rd = () => o.m();
try { console.log("val", String(rd())); } catch (e) { console.log("caught", (e as any).name, (e as any).message); }

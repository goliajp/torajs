class K { s: string = "a" }
const w: any = JSON.parse("null");
const u: any = JSON.parse('{"a":1}').b;
const o: { s: string } = { s: "i" };
o.s = w as string;
try { console.log(o.s.length); } catch (e) { console.log("TE", e instanceof TypeError); }
const p: { t: string } = { t: u as string };
try { console.log(p.t.length); } catch (e) { console.log("TE", e instanceof TypeError); }
const q: { r: string } = { r: w as string };
try { console.log(q.r.length); } catch (e) { console.log("TE", e instanceof TypeError); }
const k = new K();
k.s = w as string;
try { console.log(k.s.length); } catch (e) { console.log("TE", e instanceof TypeError); }
const ok: { v: string } = { v: "i" };
ok.v = JSON.parse('"abc"') as string;
console.log(ok.v.length, ok.v);

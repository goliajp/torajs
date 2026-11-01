// §13.15.2 — `x op= v` reads x before it evaluates v: in the dead zone
// the read throws and v never runs
function side(): number { console.log("side"); return 1; }
function bump(): void { x += side(); }
function cat(): void { s += String(side()); }
function spelled(): void { x = x * 10 + side(); }
try { bump(); } catch (e: any) { console.log("threw", e && e.constructor && e.constructor.name); }
try { cat(); } catch (e: any) { console.log("threw", e && e.constructor && e.constructor.name); }
try { spelled(); } catch (e: any) { console.log("threw", e && e.constructor && e.constructor.name); }
export let x: number = 1;
export let s: string = "a";
bump();
cat();
spelled();
console.log(x, s);

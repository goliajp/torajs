// a primitive descriptor is a TypeError (6.2.6.5 step 1)
const vals: any[] = [1, "s", true, undefined, null, Symbol("q"), 10n];
for (const v of vals) {
  try { Object.defineProperty({}, "x", v); console.log("no throw", typeof v); }
  catch (e: any) { console.log(typeof v, e instanceof TypeError); }
  try { Object.defineProperties({}, { x: v }); console.log("no throw", typeof v); }
  catch (e: any) { console.log(typeof v, e instanceof TypeError); }
  try { Object.create(null, { x: v }); console.log("no throw", typeof v); }
  catch (e: any) { console.log(typeof v, e instanceof TypeError); }
}
// Object.prototype carries a field but the primitive check comes first
(Object.prototype as any).value = 1;
try { Object.defineProperty({}, "x", 3 as any); console.log("no throw"); }
catch (e: any) { console.log(e instanceof TypeError); }
delete (Object.prototype as any).value;

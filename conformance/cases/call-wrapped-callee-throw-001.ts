// a function whose only raise is calling a cast, a conditional or a
// comma-sequenced callee: the raise reaches the caller's catch
function viaCast(): number {
  const h: any = 5;
  (h as any)();
  return 1;
}
function viaTernary(flag: boolean): number {
  const h: any = 5;
  const k: any = 6;
  (flag ? h : k)();
  return 1;
}
function viaSequence(): number {
  const h: any = 5;
  (0, h)();
  return 1;
}
function viaNullish(): number {
  const h: any = null;
  const k: any = 7;
  (h ?? k)();
  return 1;
}
try { viaCast(); console.log("no throw"); } catch (e) { console.log("cast", e instanceof TypeError); }
try { viaTernary(true); console.log("no throw"); } catch (e) { console.log("ternary", e instanceof TypeError); }
try { viaSequence(); console.log("no throw"); } catch (e) { console.log("sequence", e instanceof TypeError); }
try { viaNullish(); console.log("no throw"); } catch (e) { console.log("nullish", e instanceof TypeError); }
console.log("end");

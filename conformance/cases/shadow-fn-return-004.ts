function h(x: number): number { return x / 2; }
function blockVar(c: boolean) { if (c) { var h = () => "V"; } return h(); }
function loopVar(fs: (() => string)[]) { for (const h of fs) return h(); return "none"; }
function caught() { try { throw () => "T"; } catch (h) { return h(); } }
function mapped() { const h = (x: number) => "s" + x; return [1, 2].map(h); }
console.log(blockVar(true), typeof blockVar(true));
try { console.log(blockVar(false)); } catch (e) { console.log("caught", (e as Error).name); }
console.log(loopVar([() => "O"]), loopVar([]), caught(), typeof caught());
console.log(mapped()[0], typeof mapped()[0], h(9));

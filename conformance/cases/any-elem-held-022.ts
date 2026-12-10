class C { a: number = 1; b: string = "bb"; hi(): string { return "C.hi " + this.b + " " + this.a } }
function rc(v: any): C[] { return v }
const a = rc([new C(), JSON.parse("5")]);
try { console.log(a[1].hi()); } catch (e) { console.log("THROW", e instanceof TypeError); }

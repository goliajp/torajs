function fnA(x: any): string { return "A" + x; }
function fnB(x: any): string { return "B" + x; }
const sel = process.argv.length < 99;
export const f = sel ? fnA : fnB;
export const g = !sel ? fnA : fnB;

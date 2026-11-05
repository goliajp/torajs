// in t, `Map` is the builtin: b's class of that name is b's alone
export class Tally extends Map<string, number> {}
await 0;
const t = new Tally();
t.set("k", 1);
console.log("t", t.get("k"), t.size, t instanceof Map);

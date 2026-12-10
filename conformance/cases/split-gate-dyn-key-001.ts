// `split` reached through a key computed at run time: the source never
// spells the name, and the call goes through dynamic dispatch.
const s: string = ["hel", "lo"].join("");
const a: string[] = [s, s + "!"];
const k: string = ["spl", "it"].join("");
const r = (s as any)[k]("l");
r.push("z" + s);
console.log(r.join("+"), r.length);

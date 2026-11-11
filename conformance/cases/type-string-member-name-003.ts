// `typeof` of an object whose keys hold `:` and `?` names the same
// members: the query's annotation spells each name so it reads back.
const proto = { "x:y": 1, plain: 2, "q?": 3 };
type Pt = typeof proto;
const c: Pt = { "x:y": 5, plain: 6, "q?": 7 };
console.log(c["x:y"] + c.plain + c["q?"]);
function h(p: typeof proto): number { return p["x:y"] * 100 + p.plain + p["q?"]; }
console.log(h(proto), h(c));

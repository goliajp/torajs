// Loops over `q.split(sep)` where `q` is `any`: the value may be a
// string or any object with a `split` method, and each loop reads
// whatever that call answers.
function forI(q: any) {
  const p = q.split("&");
  for (let i = 0; i < p.length; i++) console.log("for", i, p[i]);
}
function forOf(q: any) {
  for (const t of q.split("-")) console.log("of", t);
}
function indexed(q: any) {
  const p = q.split(",");
  let i = 0;
  while (i < p.length) {
    console.log("idx", p[i]);
    i++;
  }
}
function typed(q: any) {
  const r = q.split("&");
  const s: string[] = r;
  console.log("typed", s.length, s[0], s[s.length - 1]);
}
function plain(s: string) {
  const p = s.split("/");
  for (let i = 0; i < p.length; i++) console.log("str", p[i]);
  for (const t of s.split("/")) console.log("str-of", t);
}

const splitter = {
  split(sep: string) {
    return ["x" + sep, "y"];
  },
};
forI("a&b&c");
forI(splitter);
forOf("c-d");
forOf(splitter);
indexed("1,2");
indexed(splitter);
typed("u&v&w");
typed(splitter);
plain("p/q");

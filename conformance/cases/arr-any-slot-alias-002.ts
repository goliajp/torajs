// An element written through a typed binding that shares an `any`
// array is seen through the any name, and the other way round; the
// slot's old element is released as the new one goes in.
function annotated(q: any) {
  const r = q.split("&");
  const s: string[] = r;
  s[0] = "z";
  r[1] = "q";
  console.log("annotated", s.join("|"), r[0], s[1], s === r);
  s[2] = s[0] + r[1];
  console.log("annotated-2", r.join("|"), s.length);
}
function asserted(q: any) {
  const r = q.split("&");
  const s = r as string[];
  s[0] = "z";
  r[1] = "q";
  console.log("asserted", s.join("|"), r[0], s[1], s === r);
}
function churn(q: any) {
  const r = q.split(",");
  const s: string[] = r;
  for (let i = 0; i < 1000; i++) s[i % s.length] = "v" + i;
  console.log("churn", r.join(","));
}

annotated("a&b&c");
annotated({ split: (sep: string) => ["x" + sep, "y", "w"] });
asserted("a&b");
churn("p,q,r");

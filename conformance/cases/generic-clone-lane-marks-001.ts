// the scalar lanes the AST pipeline marks last are not carried onto a
// generic specialization's copy: each copy lowers those sites the general
// way and must read the same values as the plain function
function lanes<T>(tag: T, s: string): string {
  const m = s.match(/b+/);
  const mlen = m === null ? -1 : m[0].length;
  let e = /(c)(d)?/.exec(s);
  const at = e === null ? -1 : e.index;
  const parts = s.split(",").length;
  const tl = s.trim().length;
  const up = s.replace(/a/g, (x) => x.toUpperCase());
  return [typeof tag, mlen, at, parts, tl, up].join(" ");
}

function plain(tag, s: string): string {
  const m = s.match(/b+/);
  const mlen = m === null ? -1 : m[0].length;
  let e = /(c)(d)?/.exec(s);
  const at = e === null ? -1 : e.index;
  const parts = s.split(",").length;
  const tl = s.trim().length;
  const up = s.replace(/a/g, (x) => x.toUpperCase());
  return [typeof tag, mlen, at, parts, tl, up].join(" ");
}

const s = " abbb,c,a ";
console.log(lanes(1, s));
console.log(lanes("k", s));
console.log(lanes(true, "xyz"));
console.log(plain(1, s));
console.log(plain("k", "xyz"));

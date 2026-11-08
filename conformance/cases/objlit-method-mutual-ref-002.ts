// a capture that is really missing still raises at run time when a
// later initializer was typed ahead of its declaration
var p = 1;
var q = {
  m() {
    return p + (zz as any);
  },
};
var r = {
  n() {
    return q;
  },
};
try {
  console.log(q.m());
} catch (e) {
  console.log(e instanceof ReferenceError);
}
console.log(r.n() === q);

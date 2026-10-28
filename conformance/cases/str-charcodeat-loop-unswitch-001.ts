// A loop's charCodeAt over a string that does not change across the
// loop tests the string's encoding once, in front of two copies of the
// loop; both copies run here, on Latin-1 and on UTF-16 strings built
// the same way. The ring store and the hoisted concat are the
// escaping-concat shape; `plain` is the bare read.
function sum(prefix: string, tail: string, n: number): number {
  const ring: string[] = ['', '', '', ''];
  let total = 0;
  for (let i = 0; i < n; i = i + 1) {
    const s = prefix + tail;
    ring[i & 3] = s;
    total = total + s.charCodeAt(i & 7);
  }
  return total + ring[(n - 1) & 3].length;
}
console.log(sum('abcdefgh', 'ij', 37));
console.log(sum('abcdéfgh', 'ij', 37));
console.log(sum('αβγδεζηθ', 'ικ', 37));
console.log(sum('', '', 0));

function plain(s: string, n: number): number {
  let acc = 0;
  for (let i = 0; i < n; i++) acc = acc + s.charCodeAt(i % s.length);
  return acc;
}
console.log(plain('hello world', 50));
console.log(plain('héllo wörld', 50));
console.log(plain('日本語テキスト', 50));

// the wide arm past the Latin-1 range, and a surrogate pair's halves
function last(s: string): number {
  let code = 0;
  for (let i = 0; i < s.length; i++) code = code * 31 + s.charCodeAt(i);
  return code;
}
console.log(last('abc'), last('añb'), last('a😀b'));

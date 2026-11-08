// A top-level function the program names fetch is the one its bare
// calls reach, not the host's; nothing is requested.

function fetch(u: string): number {
  return u.length;
}

console.log(fetch("abc"));
const f = fetch;
console.log(f("abcd"), typeof fetch);

// V3-18 wedge — TS optional parameter syntax `name?: T` on
// function declarations, class methods, and arrow fns. Per TS
// spec §3.9.2.4 the `?` lets the call site omit the arg, which
// then reads undefined; the parameters passed null here also spell
// `| null`. Pre-fix tora's parser bailed with 'expected `,` or `)`,
// got Question'.

function id(s?: string | null): string | null | undefined { return s }
console.log(id("hi"))                  // hi
console.log(id(null))                  // null

function isAbsent(x?: string | null): boolean { return x === null }
console.log(isAbsent("hi"))            // false
console.log(isAbsent(null))            // true

// Ternary join over `T` and a nullable `T` — the `!` postfix
// strips the nullish members inside the else branch.
function greet(name?: string | null): string {
  return name === null ? "anon" : name!
}
console.log(greet("alice"))            // alice
console.log(greet(null))               // anon

// Arrow fn optional param with explicit return type that
// contains `| null` (requires arrow-fn lookahead to skip past
// the union suffix).
let lookup = (key?: string | null): string | null | undefined => key
console.log(lookup("x"))               // x
console.log(lookup(null))              // null

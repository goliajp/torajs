// V3-18 wedge — TS optional field syntax `field?: T` in `type`
// alias bodies and inline-obj type annotations. Per TS spec §3.9,
// optional fields permit absence and admit undefined; the fields
// written null here also spell `| null`. Pre-fix tora's parser
// bailed with 'expected `:` after field name, got Question'.

type O = { a: number; b?: string | null }
let o: O = { a: 1, b: null }
console.log(o.a)                       // 1
console.log(o.b)                       // null
console.log(o.b === null)              // true

let o2: O = { a: 2, b: "hello" }
console.log(o2.a)                      // 2
console.log(o2.b)                      // hello
console.log(o2.b === null)             // false

// Inline-obj annotation (no `type` alias).
let p: { name?: string | null; arr?: number[] } = { name: null, arr: [1, 2, 3] }
console.log(p.name)                    // null
console.log(p.arr)                     // [ 1, 2, 3 ]

// Multiple optional fields.
type Person = { id: number; bio?: string; tags?: string[] }
let q: Person = { id: 7, bio: "engineer", tags: ["ts", "rust"] }
console.log(q.id)                      // 7
console.log(q.bio)                     // engineer
console.log(q.tags)                    // [ 'ts', 'rust' ]

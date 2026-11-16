// A generator of an object type with a nested object field yields
// objects whose `b` is `any` by the return type of the function that
// made them: each step's value is the object as made, so `b` holds the
// number or the very object the function put there. The reads of a `b`
// holding a number that tr refuses are in layout-escape-struct-slot-020.
type P = { b: { k: number } };
function mkn(): { b: any } { return { b: 5 }; }
function mko(): { b: any } { return { b: JSON.parse('{"z":1,"k":8}') }; }
function* g(): Generator<P> { yield mkn(); yield mko(); }
function* h(): Generator<P> { yield mko(); }
for (const q of g()) console.log(JSON.stringify(q));
for (const q of h()) console.log(typeof q.b, q.b.k);

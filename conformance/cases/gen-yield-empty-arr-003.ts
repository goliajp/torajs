// A generator whose yield type is inferred yields an empty array
// literal: the step's value is read and printed, in a function and at
// the top level.
function* inferred() {
  yield [];
  yield [1, 2];
}

function show() {
  const it = inferred();
  console.log(it.next().value);
  console.log(it.next().value);
}
show();

for (const v of inferred()) {
  console.log(v);
}

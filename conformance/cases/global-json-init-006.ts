// A function called before a top-level `const v: any = JSON.parse(..)`
// runs reads the binding in its temporal dead zone and throws a
// ReferenceError; after the declaration it reads the parsed value.

function read() {
  return v.k;
}

try {
  read();
  console.log("no throw");
} catch (e) {
  console.log(e instanceof ReferenceError);
}
const v: any = JSON.parse('{"k":"z"}');
console.log(read());

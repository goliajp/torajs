// the union a class-or-scalar conditional answers: a fresh instance
// arm, narrowing by typeof and instanceof, and an Error subclass arm
class C {
  x = 1;
}
class E extends Error {}
const far = process.argv.length > 100;
const near = process.argv.length > 0;

for (let i = 0; i < 3; i++) {
  const v = i === 1 ? "s" + i : new C();
  if (typeof v === "string") {
    console.log("str", v.length);
  } else {
    console.log("obj", v.x);
  }
  if (v instanceof C) {
    console.log("is C", v.x + i);
  }
}

const err = near ? new E("boom") : 1;
console.log(typeof err, err instanceof E, err instanceof Error);
const num = far ? new E("x") : 2;
console.log(typeof num, num);

// A class whose parent is declared later in the same statement list
// reads the parent's binding before it is initialized (§15.7.14,
// §9.1.1.1.6): the definition throws a ReferenceError where it is
// written. The output before it stands; nothing after it runs. bun
// treats these top-level classes as hoisted and runs on, so this case
// declares its output.
// exit-code: 1
console.log("pre");
export class B extends A {
  y = 2;
}
console.log("mid");
export class A {
  x = 1;
}
console.log("post", new B().y);

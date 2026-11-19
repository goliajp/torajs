// A direct eval in a class field initializer whose text holds a
// generator function expression (§15.7.1, §19.2.1.1).

class C {
  x = eval("[function*(){ yield 2; }]");
}
console.log(new C().x[0]().next().value);

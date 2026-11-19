// A direct eval statement whose text holds a generator function
// expression (§19.2.1.1, §15.5).

eval("[function*(){}]");
console.log("array");
eval("(function*(){})");
console.log("paren");
eval("({ g: function*(){} })");
console.log("object");
eval("[[function*(){ yield 1; }]]");
console.log("nested");

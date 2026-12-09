// a String.prototype method the program replaces, called on an element
// of an array binding that holds an `any` value
String.prototype.toUpperCase = function () { return "UP"; };
const c: string[] = JSON.parse('["ab","cd"]');
console.log(c[0].toUpperCase());

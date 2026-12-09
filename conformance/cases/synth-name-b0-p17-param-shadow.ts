class A { greet(): string { return "A"; } }
class B extends A { greet(): string { return "B"; } }
function run(__dispatch_greet: (a: A) => string, xs: A[]): string { return xs.map(__dispatch_greet).join(","); }
console.log(run((a) => "u" + a.greet(), [new A(), new B()]));

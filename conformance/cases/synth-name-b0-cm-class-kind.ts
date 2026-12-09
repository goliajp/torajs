class A { m(): string { return "A.m"; } }
class __cm_A__m { v = 1; }
class __new_A { v = 2; }
console.log(new A().m(), new __cm_A__m().v, new __new_A().v);

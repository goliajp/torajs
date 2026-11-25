function make(k: number): any { class E extends TypeError { get k(): number { return k; } } return new E("m"); }
const e: any = make(7);
console.log(e.message, e.k, e instanceof TypeError, e.name);

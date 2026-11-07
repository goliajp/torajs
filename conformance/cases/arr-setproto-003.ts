// instanceof on a typed array asks its chain once the program can
// re-parent one

const e: any[] = [1];
Object.setPrototypeOf(e, null);
console.log(e instanceof Array, e instanceof Object);

const d: number[] = [1, 2];
Object.setPrototypeOf(d, Date.prototype);
console.log(d instanceof Array, d instanceof Object, d instanceof Date);

const bare: any[] = [];
Object.setPrototypeOf(bare, Object.create(null));
console.log(bare instanceof Array, bare instanceof Object);

const sub: any[] = [3];
Object.setPrototypeOf(sub, Object.create(Array.prototype));
console.log(sub instanceof Array, sub instanceof Object);

// an array this program never re-parents stays an Array
const u = [1, 2, 3];
console.log(u instanceof Array, u instanceof Object, u instanceof Date);

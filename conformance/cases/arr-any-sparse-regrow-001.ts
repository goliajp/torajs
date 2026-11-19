// a sparse tail shortened to a length still past its slots, then grown below the dense limit
const a: any[] = [1, 2];
a.length = 4294967295;
a.length = 100;
a.length = 200;
console.log(a.length, 0 in a, 1 in a, 2 in a, 50 in a, 99 in a, 100 in a, 199 in a);
console.log(a[2], a[50], a[99], a[150], Object.keys(a).join());
let c = 0;
try { a.forEach(() => { c++ }); console.log("forEach", c) } catch (e) { console.log("forEach threw", (e as Error).name) }
try { console.log(a.indexOf(2), a.includes(undefined), a.filter(() => true).length) } catch (e) { console.log("search threw", (e as Error).name) }
try { console.log(JSON.stringify(a.slice(0, 5))) } catch (e) { console.log("slice threw", (e as Error).name) }

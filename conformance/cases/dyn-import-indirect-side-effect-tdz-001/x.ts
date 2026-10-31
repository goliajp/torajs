try { console.log(y); } catch (e) { console.log("tdz", e instanceof ReferenceError); }
let y;
console.log("y", y);

// exit-code: 1
// §25.5.2.4 step 10 with no try around the call: the TypeError ends
// the program at the call, so nothing after it prints.

const o = { xs: [1n] };
console.log("before");
console.log(JSON.stringify(o.xs));
console.log("next");

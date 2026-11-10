// Iterator.zip / Iterator.zipKeyed read `mode` and `padding` off the
// options object with [[Get]]: a getter runs, once, in that order, and
// `padding` is read only in the longest mode.
var log: string[] = [];
var options: any = {
  get mode() {
    log.push("get mode");
    return "longest";
  },
  get padding() {
    log.push("get padding");
    return [];
  },
};
var r = Iterator.zip([[1, 2], [3]], options).toArray();
console.log(JSON.stringify(r), log.join(","));

var typed = {
  get mode() {
    return "longest";
  },
};
console.log(JSON.stringify(Iterator.zip([[1, 2], [3]], typed).toArray()));

var keyedLog: string[] = [];
var opts: any = {
  get mode() {
    keyedLog.push("mode");
    return "longest";
  },
  get padding() {
    keyedLog.push("padding");
    return { a: "pa", b: "pb" };
  },
};
var k = Iterator.zipKeyed({ a: [1, 2], b: [3] }, opts).toArray();
console.log(JSON.stringify(k), keyedLog.join(","));

var bad: any = {
  get mode() {
    return 7;
  },
};
try {
  Iterator.zip([[1]], bad);
} catch (e) {
  console.log("bad mode", e instanceof TypeError);
}
var thrower: any = {
  mode: "longest",
  get padding() {
    throw new RangeError("p");
  },
};
try {
  Iterator.zip([[1]], thrower);
} catch (e) {
  console.log("padding throws", e instanceof RangeError, (e as Error).message);
}
var short: any = {
  get mode() {
    return "shortest";
  },
  get padding() {
    throw new Error("unread");
  },
};
console.log(JSON.stringify(Iterator.zip([[1, 2], [3]], short).toArray()));
var strict: any = {
  get mode() {
    return "strict";
  },
};
try {
  Iterator.zip([[1, 2], [3]], strict).toArray();
} catch (e) {
  console.log("strict", e instanceof TypeError);
}

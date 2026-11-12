"use strict";
console.log("c body");
try {
  require("./e.mjs");
  console.log("no error");
} catch (x) {
  console.log(x.name, x.code, x instanceof Error);
  console.log(x.message.split(__dirname + "/").join(""));
}

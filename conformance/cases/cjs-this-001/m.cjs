"use strict";
console.log(this === module.exports, this === exports);
this.x = 1;
exports.y = 2;
const arrow = () => this;
arrow().z = 3;
function plain() {
  return this;
}
console.log(arrow() === exports, plain() === undefined);

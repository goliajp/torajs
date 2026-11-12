"use strict";
// a name written after a nested call still counts: the names are read
// once the body has finished
exports.a = "A";
function setLate() {
  exports.late = "L";
}
setLate();

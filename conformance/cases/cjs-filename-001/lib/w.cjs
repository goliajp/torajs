"use strict";
__filename = 42;
exports.written = __filename;
exports.later = function () {
  return __filename + 1;
};
{
  const __dirname = "own";
  exports.own = __dirname;
}

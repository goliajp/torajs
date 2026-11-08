// one check imported alone: the accessors the others borrow are never
// looked up, and the check still reads the value's own slots
import { isDate } from "node:util/types";

class Stamp extends Date {}
const fake = Object.create(Date.prototype);
console.log(isDate(new Date(0)), isDate(new Stamp(0)), isDate(fake));
console.log(isDate({}), isDate(null), isDate(0), isDate("2020-01-01"));

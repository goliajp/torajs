// A library's `function Number` reassigned to a non-function value: the
// named import is a live binding to it (§16.2.1.6.4 CreateImportBinding),
// so it reads the number afterwards; the entry's bare `Number` is still
// the global conversion.
import { Number as N, clobber, peek } from "./shadow-builtin-lib-reassign-002-lib";
console.log(N(1), peek(), Number("7") + 1);
clobber();
console.log(typeof N, N, peek(), Number("8") + 1);

// every export here is an import binding of this module
import { foo, twice as double } from "./dep.ts";
import * as dep from "./dep.ts";
import defer * as lazy from "./later.ts";
export { foo, double, dep, dep as again, lazy as default };

// A top-level binding initialized with an assertion of an `any` value
// keeps that value as is (§13.5); the importing module's function body
// reads the exported binding and hands it to a typed parameter.

import { get, h, p, one } from "./lib.ts"

function h2(): number { return one(p) }
console.log(get(), h(), h2())

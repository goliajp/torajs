import { E, e } from "./t.ts";
console.log("main", e instanceof E, new E().tag(), new Error("x") instanceof E);

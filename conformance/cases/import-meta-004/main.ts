import { run, meta } from "./lib.js";

const m: any = run();
console.log(m === meta(), m.main, import.meta.main);

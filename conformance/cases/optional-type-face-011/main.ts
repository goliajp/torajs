import type {Face,Other} from "./lib";interface A extends Face{} interface B extends Other{} const a:A={};const b:B={}; console.log(a.x,b.x);

import type {Face} from "./lib";import type {Other} from "./b"; interface D extends Face{} interface E extends Other{} const d:D={}; const e:E={x:7};console.log(d.x,e.x);

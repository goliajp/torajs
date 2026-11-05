import { C, v } from "./t.ts";
try {
  C.f();
  console.log("no throw");
} catch (e) {
  console.log((e as Error).constructor.name, v);
}

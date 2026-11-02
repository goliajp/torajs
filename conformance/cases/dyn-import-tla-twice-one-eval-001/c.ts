import { log, gate } from "./log.ts";
log.push("start");
gate.started();
await new Promise((r: any) => {
  gate.open = r;
});
log.push("end");
export const v: number = log.length;

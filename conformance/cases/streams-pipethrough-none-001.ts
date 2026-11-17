// a program that spells no writable class: pipeThrough still reads both members before it throws
const log: string[] = [];
const bad: any = {
  get writable() { log.push("writable"); return {}; },
  get readable() { log.push("readable"); return new ReadableStream(); },
};
try { new ReadableStream().pipeThrough(bad); } catch (e: any) { console.log(e.name, log.join(" ")); }

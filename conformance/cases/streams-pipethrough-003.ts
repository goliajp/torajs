// pipeThrough reads readable then writable from the pair before it checks either
const log: string[] = [];
const rs = new ReadableStream();
const pair: any = {
  get writable() { log.push("writable"); return new WritableStream(); },
  get readable() { log.push("readable"); return rs; },
};
console.log(new ReadableStream().pipeThrough(pair) === rs, log.join(" "));
const bad: any = {
  get writable() { log.push("writable2"); return {}; },
  get readable() { log.push("readable2"); return rs; },
};
try { new ReadableStream().pipeThrough(bad); } catch (e: any) { console.log(e.name, log.join(" ")); }

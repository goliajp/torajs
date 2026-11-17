// pipeThrough pipes into the pair's writable side and answers its
// readable side; a locked source or writable side, or a pair member of
// the wrong class, throws a TypeError at once; a plain pair object works
const src = (): ReadableStream => new ReadableStream({ start(c: any) { c.enqueue(1); c.enqueue(2); c.close(); } });
const ts = new TransformStream({ transform(x: any, c: any) { c.enqueue(x * 10); } });
const s = src();
const out = s.pipeThrough(ts);
console.log(out === ts.readable, s.locked, ts.writable.locked);
const got: any[] = [];
out.pipeTo(new WritableStream({ write(x: any) { got.push(x); }, close() { console.log("sink close", got.join(",")); } }));
const locked = src();
locked.getReader();
try { locked.pipeThrough(new TransformStream()); } catch (e: any) { console.log("locked source", e.name); }
const t2 = new TransformStream();
t2.writable.getWriter();
try { src().pipeThrough(t2); } catch (e: any) { console.log("locked writable", e.name); }
try { src().pipeThrough({ readable: 1, writable: new WritableStream() } as any); } catch (e: any) { console.log("bad readable", e.name); }
try { src().pipeThrough({ readable: new ReadableStream(), writable: 1 } as any); } catch (e: any) { console.log("bad writable", e.name); }
const pair = { writable: new WritableStream({ write(x: any) { console.log("pair write", x); } }), readable: new ReadableStream() };
console.log(src().pipeThrough(pair) === pair.readable);

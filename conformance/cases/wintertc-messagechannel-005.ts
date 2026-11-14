// close() (HTML §9.4.5) disentangles both ports: a port closed before
// its message task ran hears nothing, a message posted before the
// sender closed still arrives, and posting on or to a closed port goes
// nowhere without a throw; a closed port cannot be transferred. A
// started port that is never closed does not keep the process open
// once its messages ran.
function attempt(label: string, f: () => void): void {
  try {
    f();
    console.log(label, "ok");
  } catch (e) {
    console.log(label, (e as Error).name);
  }
}
const a = new MessageChannel();
a.port2.onmessage = (e: MessageEvent) => console.log("a got", e.data);
a.port1.postMessage(1);
a.port2.close();

const b = new MessageChannel();
b.port2.onmessage = (e: MessageEvent) => console.log("b got", e.data);
b.port1.postMessage(1);
b.port1.close();

const d = new MessageChannel();
console.log("close answers", d.port1.close(), d.port1.close());
attempt("post on closed", () => d.port1.postMessage("from closed"));
d.port2.onmessage = (e: MessageEvent) => console.log("d2 got", e.data);
attempt("post to closed", () => d.port2.postMessage("to closed"));
d.port1.onmessage = (e: MessageEvent) => console.log("d1 got", e.data);
attempt("transfer closed", () => new MessageChannel().port1.postMessage(0, [d.port1]));

const f = new MessageChannel();
f.port2.onmessage = (e: MessageEvent) => console.log("f got", e.data);
f.port1.postMessage("last");
console.log("end of script");

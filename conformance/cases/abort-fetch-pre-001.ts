// a fetch whose init carries an AbortSignal that is already aborted
// rejects with the signal's reason once the request is built (Fetch
// §5.1 fetch() step 3: the request's conversions, a GET or HEAD body
// among them, come first); a signal that is not an AbortSignal is the
// TypeError of the init's WebIDL conversion; a null signal is none. No
// request is sent in any of these: the address is one nothing listens
// on, so the null case ends in the network error.
const url = "http://127.0.0.1:1/";

function report(tag: string, reason: any): (e: any) => void {
  return (e: any) => {
    if (e === reason) {
      console.log(tag, "rejected with the reason itself");
    } else if (e instanceof Error) {
      console.log(tag, e.name, e.message);
    } else {
      console.log(tag, typeof e, String(e));
    }
  };
}

async function main(): Promise<void> {
  const fulfilled = (r: any) => console.log("fulfilled", r.status);
  const custom = { why: "custom" };
  await fetch(url, { signal: AbortSignal.abort() }).then(fulfilled, report("abort()", undefined));
  await fetch(url, { signal: AbortSignal.abort(custom) }).then(fulfilled, report("abort(custom)", custom));
  const ac = new AbortController();
  ac.abort("a string reason");
  await fetch(url, { signal: ac.signal }).then(fulfilled, report("controller", undefined));
  await fetch(url, { signal: 1 as any }).then(fulfilled, report("signal 1", undefined));
  await fetch(url, { signal: {} as any }).then(fulfilled, report("signal {}", undefined));
  await fetch(url, { method: "GET", body: "x", signal: AbortSignal.abort() }).then(fulfilled, (e: any) =>
    console.log("get with a body", e.name),
  );
  const init: any = { signal: AbortSignal.abort(custom) };
  await fetch(url, init).then(fulfilled, report("init through any", custom));
  await fetch(url, { signal: null }).then(fulfilled, (e: any) => console.log("null", e.name));
}

main();

//! The `fetch` of a program with the injected `AbortSignal`: a request
//! whose init has a signal not aborted yet is sent through
//! [`ABORTABLE`]. That kernel answers it pending when the runtime's own
//! client covers the URL, and refuses it with a TypeError otherwise
//! (the host's client cannot be cancelled), so which URLs abort is
//! decided where the URL is known in full, at run time. Its promise
//! settles once the response's head is whole, and the promise [`BODY`]
//! answers once its body is; the response reads its body off the
//! latter (`Response.__pend`), each read a promise of its own. The
//! signal's abort steps (DOM §3.1.2) abort the request through
//! [`ABORT`] and reject the fetch with the signal's reason (Fetch §5.1
//! fetch(), step 11), or, once the response came, its body, whose
//! reading then rejects with that reason ("abort the fetch", step 5:
//! the body's stream errors). A request whose body is whole removes its
//! abort step again (DOM §3.1.2 "remove"), so a signal shared by many
//! requests does not keep one step per request. A body nothing reads
//! rejects unobserved, as an errored stream does; a read the program
//! leaves unhandled rejects unhandled.

use crate::ssa_lower_call_class_synth::fetch::{ABORT, ABORTABLE, BODY, KERNEL};

/// Where the request conversion leaves a signal not aborted, for the
/// function to take at once.
pub(super) const SLOT: &str = "let __fetch_signal: any = null;\n";

/// The full function `name` of a program whose `AbortSignal` class is
/// `class`, its `init` with the initializer `default`; `then` reads the
/// response string of a request sent without a signal.
pub(super) fn full_fn(name: &str, default: &str, class: &str, then: &str) -> String {
    format!(
        "function {name}(input: any, init: any{default}): Promise<Response> {{
  let req: string[];
  try {{
    req = __fetch_request(input, init);
  }} catch (e) {{
    __fetch_signal = null;
    return Promise.reject(e);
  }}
  const signal: any = __fetch_signal;
  __fetch_signal = null;
  const url = req[0];
  const sent = req[4] === \"1\" ? 1 : 0;
  if (signal === null) {{
    return {KERNEL}(url, req[1], req[2], req[3], sent).{then};
  }}
  const p = {ABORTABLE}(url, req[1], req[2], req[3], sent);
  const body = {BODY}(p);
  return new Promise<Response>((resolve: (r: Response) => void, reject: (e: any) => void): void => {{
    let done = (t: string): void => {{}};
    let fail = (e: any): void => {{}};
    const step = (): void => {{
      if ({ABORT}(p) !== 0) {{
        reject(signal.reason);
        fail(signal.reason);
      }}
    }};
    {class}.__onAbort(signal, step);
    p.then((raw: string): void => {{
      const b = new Promise<string>((ok: (t: string) => void, no: (e: any) => void): void => {{
        done = ok;
        fail = no;
      }});
      body.then((t: string): void => {{
        {class}.__offAbort(signal, step);
        done(t);
      }}, (e: any): void => {{
        {class}.__offAbort(signal, step);
        fail(e);
      }});
      b.catch((e: any): void => {{}});
      try {{
        const r = __fetch_response(String(raw));
        Response.__pend(r, b);
        resolve(r);
      }} catch (e) {{
        {class}.__offAbort(signal, step);
        {ABORT}(p);
        reject(e);
      }}
    }}, (e: any): void => {{
      {class}.__offAbort(signal, step);
      reject(e);
    }});
  }});
}}
"
    )
}

//! The `fetch` of a program with the injected `AbortSignal`: a request
//! whose init has a signal not aborted yet is sent abortable. The
//! kernel answers it pending when the runtime's own client covers the
//! URL, and refuses it with a TypeError otherwise (the host's client
//! cannot be cancelled), so which URLs abort is decided where the URL
//! is known in full, at run time. The signal's abort steps (DOM §3.1.2)
//! abort the request through [`ABORT`] and reject the fetch with the
//! signal's reason (Fetch §5.1 fetch(), step 11), unless the response
//! came first. A request that settles removes its abort step again
//! (DOM §3.1.2 "remove"), so a signal shared by many requests does not
//! keep one step per request.

use crate::ssa_lower_call_class_synth::fetch::{ABORT, KERNEL};

/// Where the request conversion leaves a signal not aborted, for the
/// function to take at once.
pub(super) const SLOT: &str = "let __fetch_signal: any = null;\n";

/// The full function `name` of a program whose `AbortSignal` class is
/// `class`, its `init` with the initializer `default`; `then` reads the
/// response string.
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
  const p = {KERNEL}(url, req[1], req[2], req[3], sent + 2);
  return new Promise<Response>((resolve: (r: Response) => void, reject: (e: any) => void): void => {{
    const step = (): void => {{
      if ({ABORT}(p) !== 0) {{
        reject(signal.reason);
      }}
    }};
    {class}.__onAbort(signal, step);
    p.then((raw: string): void => {{
      {class}.__offAbort(signal, step);
      try {{
        resolve(__fetch_response(String(raw)));
      }} catch (e) {{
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

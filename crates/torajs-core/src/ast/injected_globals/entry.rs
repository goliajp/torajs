//! The one entry that scans the program for the names the parent
//! module lists and runs each injection the program needs.

use super::{
    Ast, Expr, fetch_demand, fetch_direct, fetch_native, global_events, headers, inject_base64,
    inject_blob, inject_crypto, inject_dom_exception, inject_event, inject_fetch, inject_form_data,
    inject_message, inject_navigator, inject_performance, inject_request, inject_streams,
    inject_structured_clone, inject_url_pattern, response, text_codec, typeof_probe, url,
};
use text_codec::{DECODER, ENCODER};

/// The names of the module doc a program spells, found by one arena
/// scan.
#[derive(Default)]
struct Spelled {
    crypto: bool,
    dom: bool,
    url: bool,
    params: bool,
    params_spelled: bool,
    subtle_parts: u8,
    fetch: bool,
    headers: bool,
    response: bool,
    enc: bool,
    dec: bool,
    atob: bool,
    btoa: bool,
    navigator: bool,
    sclone: bool,
    event: bool,
    blob: bool,
    perf: bool,
    form: bool,
    streams: bool,
    request: bool,
    message: bool,
    pattern: bool,
}

impl Spelled {
    fn any(&self) -> bool {
        let s = self;
        (s.crypto || s.dom || s.url || s.params || s.fetch || s.headers || s.response)
            || (s.enc || s.dec || s.atob || s.btoa || s.navigator || s.sclone || s.event)
            || (s.blob || s.perf || s.form || s.streams || s.request || s.message || s.pattern)
    }

    /// Every name spelled: code compiled from a string at run time may
    /// read any of them, unseen by [`scan`].
    fn everything() -> Self {
        Spelled {
            crypto: true,
            dom: true,
            url: true,
            params: true,
            params_spelled: true,
            subtle_parts: inject_crypto::ALL_PARTS,
            fetch: true,
            headers: true,
            response: true,
            enc: true,
            dec: true,
            atob: true,
            btoa: true,
            navigator: true,
            sclone: true,
            event: true,
            blob: true,
            perf: true,
            form: true,
            streams: true,
            request: true,
            message: true,
            pattern: true,
        }
    }
}

/// Allocates nothing: every build runs it.
fn scan(ast: &Ast) -> Spelled {
    let mut s = Spelled::default();
    for e in &ast.exprs {
        let n = match e {
            Expr::Ident(n) | Expr::Member { name: n, .. } | Expr::New { class_name: n, .. } => n,
            // a computed key may read `searchParams` by this string, and
            // `crypto["subtle"]` (or a key operation, or a format) by the
            // strings `spelled` knows
            Expr::String(lit) => {
                s.params |= lit == url::SEARCH_PARAMS;
                s.subtle_parts |= inject_crypto::spelled(lit.as_bytes());
                continue;
            }
            _ => continue,
        };
        match n.as_str() {
            inject_crypto::NAME if !matches!(e, Expr::New { .. }) => s.crypto = true,
            inject_dom_exception::NAME | inject_dom_exception::FACTORY => s.dom = true,
            url::NAME | url::HIDDEN => s.url = true,
            url::PARAMS => (s.params, s.params_spelled) = (true, true),
            url::HIDDEN_PARAMS => s.params = true,
            url::SEARCH_PARAMS if matches!(e, Expr::Member { .. }) => s.params = true,
            n if matches!(e, Expr::Member { .. }) && inject_crypto::spelled(n.as_bytes()) != 0 => {
                s.subtle_parts |= inject_crypto::spelled(n.as_bytes())
            }
            n if n == ENCODER.name || n == ENCODER.hidden => s.enc = true,
            n if n == DECODER.name || n == DECODER.hidden => s.dec = true,
            headers::NAME => s.headers = true,
            response::NAME => s.response = true,
            inject_request::NAME => s.request = true,
            inject_url_pattern::NAME => s.pattern = true,
            inject_fetch::NAME if !matches!(e, Expr::New { .. }) => s.fetch = true,
            inject_base64::ATOB => s.atob = true,
            inject_base64::BTOA => s.btoa = true,
            inject_navigator::NAME => s.navigator = true,
            inject_performance::NAME
            | inject_performance::timing::ENTRY
            | inject_performance::timing::MARK
            | inject_performance::timing::MEASURE => s.perf = true,
            inject_structured_clone::NAME => s.sclone = true,
            inject_event::EVENT
            | inject_event::TARGET
            | inject_event::SIGNAL
            | inject_event::CONTROLLER
            | inject_event::CUSTOM
            | inject_event::ERROR
            | inject_event::REJECTION => s.event = true,
            n if global_events::NAMES.contains(&n) => s.event = true,
            inject_message::CHANNEL | inject_message::PORT | inject_message::EVENT => {
                s.message = true
            }
            inject_blob::BLOB | inject_blob::FILE => s.blob = true,
            inject_form_data::NAME => s.form = true,
            n if inject_streams::spelled(n) => s.streams = true,
            _ => {}
        }
    }
    s
}

/// Injects each name the module doc lists for a program that reads it.
/// Runs on every build, so the entry is one arena scan that allocates
/// nothing; a program that spells none of the names goes no further.
pub fn inject_web_globals(ast: &mut Ast, types: super::StreamTypeNames) {
    if super::streams_unit::inject(ast) {
        return;
    }
    let spelled = if ast.compiles_strings {
        Spelled::everything()
    } else {
        scan(ast)
    };
    // a folded `typeof` no longer spells its name: scan the program again
    if spelled.any() && typeof_probe::fold(ast) {
        return inject_web_globals(ast, types);
    }
    // the program's own expressions come before any injected source's
    let program_exprs = ast.exprs.len();
    let Spelled {
        crypto,
        mut dom,
        url,
        params,
        params_spelled,
        subtle_parts,
        fetch,
        mut headers,
        response,
        enc,
        dec,
        atob,
        btoa,
        navigator,
        sclone,
        event,
        mut blob,
        perf,
        form,
        streams,
        request,
        message,
        pattern,
    } = spelled;
    let lean = (fetch && !response && !headers)
        .then(|| fetch_demand::lean(ast))
        .flatten();
    let direct = fetch.then(|| fetch_direct::direct(ast)).flatten();
    // the calls answer the native response cell, and nothing is injected
    let native = fetch && fetch_native::native(ast, direct.as_ref());
    // the injected crypto object calls the DOMException factory
    if crypto && inject_crypto::inject(ast, subtle_parts) {
        dom = true;
    }
    // both functions throw through the DOMException factory
    if atob && inject_base64::inject(ast, inject_base64::ATOB) {
        dom = true;
    }
    if btoa && inject_base64::inject(ast, inject_base64::BTOA) {
        dom = true;
    }
    // User Timing throws through the DOMException factory and clones
    // a mark's detail through `structuredClone`
    let timing = perf && inject_performance::inject(ast);
    dom |= timing;
    // the injected event and abort classes build DOMExceptions through
    // the factory
    let (mut platform, mut signal) = (Vec::new(), None);
    // a Request's signal is an AbortSignal, and so is a writable
    // stream controller's
    let abort = (request && inject_request::wants_signal(ast))
        || (streams && inject_streams::wants_signal(ast));
    let message = message.then(|| inject_message::Want::of(ast)).flatten();
    if event || abort || message.is_some() {
        (platform, signal) = inject_event::inject(ast, abort, message.as_ref());
        dom |= !platform.is_empty();
    }
    // an entry made from a Blob is a File, which the Blob injection
    // below brings; a FormData is no value `structuredClone` copies
    let mut form_class = None;
    if let Some((class, blobs)) = form.then(|| inject_form_data::inject(ast)).flatten() {
        platform.push(class);
        blob |= blobs;
        form_class = Some(class);
    }
    // a Request's body may be a Blob or a URLSearchParams, and it reads Headers
    let urls = (url || params).then(|| url::plan(ast, params, params_spelled));
    if let Some((class, blobs)) =
        (request.then(|| inject_request::inject(ast, signal, form_class, urls.as_ref()))).flatten()
    {
        platform.push(class);
        blob |= blobs;
        headers = true;
    }
    if streams || types.any() {
        platform.extend(inject_streams::inject(ast, signal, types));
    }
    if let Some(class) = pattern.then(|| inject_url_pattern::inject(ast)).flatten() {
        platform.push(class);
    }
    // a posted message is copied with the walk
    let walk = message.as_ref().is_some_and(inject_message::Want::ports);
    let sclone = walk || ((sclone || timing) && inject_structured_clone::read_free(ast));
    let copy = (blob.then(|| inject_blob::inject(ast, sclone)).flatten()).unwrap_or_default();
    // a value it cannot clone is a DataCloneError, an instance of an
    // injected platform class among them
    if sclone {
        if let Some(class) = headers.then(|| headers::class(ast)).flatten() {
            platform.push(class);
        }
        if inject_structured_clone::inject(ast, program_exprs, &platform, &copy, walk) {
            dom = true;
        }
    }
    if dom {
        inject_dom_exception::inject(ast);
    }
    if let Some(plan) = urls {
        url::inject(ast, &plan);
    }
    text_codecs(ast, enc, dec);
    // an injected fetch answers Response objects, which keep a Headers
    let for_fetch = fetch && !native && inject_fetch::inject(ast, lean.as_ref(), direct, signal);
    ast.fetch_left_free = fetch && !for_fetch;
    if (response || for_fetch) && response::inject(ast, lean.as_ref(), for_fetch, signal) {
        headers = true;
    }
    if headers {
        headers::inject(ast, lean.as_ref());
    }
    if navigator {
        inject_navigator::inject(ast);
    }
}

/// The text encoder when `enc`, and the decoder when `dec`.
fn text_codecs(ast: &mut Ast, enc: bool, dec: bool) {
    if enc {
        text_codec::inject(ast, &ENCODER);
    }
    if dec {
        text_codec::inject(ast, &DECODER);
    }
}

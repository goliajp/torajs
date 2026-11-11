//! The built-in modules written in full as TypeScript, one source file
//! (or several) per module.

mod node_assert;
mod node_assert_api;
mod node_assert_throws;
mod node_child_process;
mod node_events;
mod node_http;
mod node_http_client;
mod node_http_outgoing;
mod node_http_server;
mod node_internal_buffer;
mod node_os;
mod node_path;
mod node_stream;
mod node_stream_chunk;
mod node_stream_readable;
mod node_stream_transform;
mod node_stream_util;
mod node_stream_writable;
mod node_test;
mod node_test_context;
mod node_test_mock;
mod node_test_plan;
mod node_test_report;
mod node_test_report_dot;
mod node_test_report_tap;
mod node_test_run;
mod node_url;
mod node_url_legacy;
mod node_util;
mod node_util_comparisons;
mod node_util_errors;
mod node_util_fn_kind;
mod node_util_inspect;
mod node_util_inspect_format;
mod node_util_inspect_kind;
mod node_util_inspect_layout;
mod node_util_inspect_raw;
mod node_util_parse_args;
mod node_util_types;

/// A built-in module written in full as TypeScript source, as the
/// pieces it concatenates.
pub(super) fn ts_source(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "path" => Some(&[node_path::SRC]),
        "events" => Some(&[node_events::SRC]),
        "os" => Some(&[node_os::SRC]),
        "stream" => Some(&[
            node_stream::SRC,
            node_stream_chunk::SRC,
            node_stream_readable::SRC,
            node_stream_writable::SRC,
            node_stream_transform::SRC,
            node_stream_util::SRC,
        ]),
        "stream/promises" => Some(&[node_stream_util::PROMISES_SRC]),
        "child_process" => Some(&[node_child_process::SRC]),
        "http" => Some(&[
            node_http::SRC,
            node_http_outgoing::OUTGOING_SRC,
            node_http_server::SRC,
            node_http_client::CLIENT_SRC,
        ]),
        "assert" => Some(&[
            node_assert::SRC,
            node_assert_api::SRC,
            node_assert_throws::SRC,
            node_assert_api::DEFAULT_SRC,
        ]),
        "assert/strict" => Some(&[node_assert_api::STRICT_SRC]),
        "internal/util/inspect" => Some(&[
            node_util_inspect::SRC,
            node_util_inspect_raw::SRC,
            node_util_inspect_kind::SRC,
            node_util_inspect_layout::SRC,
            node_util_errors::SRC,
            node_util_inspect_format::SRC,
        ]),
        "internal/util/comparisons" => Some(&[node_util_comparisons::SRC]),
        "internal/util/fn_kind" => Some(&[node_util_fn_kind::SRC]),
        "internal/buffer" => Some(&[node_internal_buffer::SRC]),
        "util" => Some(&[node_util::SRC, node_util_parse_args::SRC]),
        "util/types" => Some(&[node_util_types::SRC]),
        "test" => Some(&node_test_context::MODULE),
        "url" => Some(&[node_url::SRC, node_url_legacy::SRC, node_url::DEFAULT_SRC]),
        "internal/test_runner/reporter" => Some(&node_test_report::SPEC),
        "internal/test_runner/mock" => Some(&[node_test_mock::MOCK_SRC]),
        "internal/test_runner/plan" => Some(&[node_test_plan::PLAN_SRC]),
        _ => None,
    }
}

/// The source of the built-in module `name`, `pieces` as [`ts_source`]
/// gives them, as a build with `reporter` reads it: the `test` module's
/// reporter module, and what the `test` module itself says for it.
pub(super) fn with_reporter(
    name: &str,
    pieces: &[&str],
    reporter: super::super::test_patterns::Reporter,
) -> String {
    use super::super::test_patterns::Reporter;
    match (name, reporter) {
        ("internal/test_runner/reporter", Reporter::Tap) => node_test_report_tap::source(),
        ("internal/test_runner/reporter", Reporter::Dot) => node_test_report_dot::SOURCE.concat(),
        ("test", Reporter::Tap) => node_test_report_tap::splice_test(pieces.concat()),
        _ => pieces.concat(),
    }
}

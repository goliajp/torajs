//! Operator punctuators whose spelling is decided by the bytes after
//! the first one (`+` `-` `*` `%` `&` `|` `<` `>` `=` `!`): each takes
//! the longest operator it can and emits exactly one token.
//! The `html_comments` guard arms for `<!--` / `-->` stay in
//! `tokenize_goal`, ahead of these.

use super::util::{emit, peek};
use super::{Spanned, Token};

/// `+` / `++` / `+=`.
pub(super) fn scan_plus(bytes: &[u8], i: &mut u32, out: &mut Vec<Spanned>, start: u32) {
    *i += 1;
    if peek(bytes, *i) == Some(b'+') {
        *i += 1;
        emit(out, Token::PlusPlus, start, *i);
    } else if peek(bytes, *i) == Some(b'=') {
        *i += 1;
        emit(out, Token::PlusEq, start, *i);
    } else {
        emit(out, Token::Plus, start, *i);
    }
}

/// `-` / `--` / `-=`.
pub(super) fn scan_minus(bytes: &[u8], i: &mut u32, out: &mut Vec<Spanned>, start: u32) {
    *i += 1;
    if peek(bytes, *i) == Some(b'-') {
        *i += 1;
        emit(out, Token::MinusMinus, start, *i);
    } else if peek(bytes, *i) == Some(b'=') {
        *i += 1;
        emit(out, Token::MinusEq, start, *i);
    } else {
        emit(out, Token::Minus, start, *i);
    }
}

/// `*` / `**` / `**=` / `*=`.
pub(super) fn scan_star(bytes: &[u8], i: &mut u32, out: &mut Vec<Spanned>, start: u32) {
    *i += 1;
    /* V3-01 — `**` exponent operator (and its compound
     * assign `**=`). JS spec: right-associative,
     * precedence higher than mul / div / mod. */
    if peek(bytes, *i) == Some(b'*') {
        *i += 1;
        if peek(bytes, *i) == Some(b'=') {
            *i += 1;
            emit(out, Token::StarStarEq, start, *i);
        } else {
            emit(out, Token::StarStar, start, *i);
        }
    } else if peek(bytes, *i) == Some(b'=') {
        *i += 1;
        emit(out, Token::StarEq, start, *i);
    } else {
        emit(out, Token::Star, start, *i);
    }
}

/// `/` / `/=` where the `/` cannot start a regex literal or a comment.
pub(super) fn scan_div(bytes: &[u8], i: &mut u32, out: &mut Vec<Spanned>, start: u32) {
    *i += 1;
    if peek(bytes, *i) == Some(b'=') {
        *i += 1;
        emit(out, Token::SlashEq, start, *i);
    } else {
        emit(out, Token::Slash, start, *i);
    }
}

/// `%` / `%=`.
pub(super) fn scan_percent(bytes: &[u8], i: &mut u32, out: &mut Vec<Spanned>, start: u32) {
    *i += 1;
    if peek(bytes, *i) == Some(b'=') {
        *i += 1;
        emit(out, Token::PercentEq, start, *i);
    } else {
        emit(out, Token::Percent, start, *i);
    }
}

/// `&` / `&&`.
pub(super) fn scan_amp(bytes: &[u8], i: &mut u32, out: &mut Vec<Spanned>, start: u32) {
    *i += 1;
    if peek(bytes, *i) == Some(b'&') {
        *i += 1;
        emit(out, Token::AmpAmp, start, *i);
    } else {
        emit(out, Token::Amp, start, *i);
    }
}

/// `|` / `||`.
pub(super) fn scan_pipe(bytes: &[u8], i: &mut u32, out: &mut Vec<Spanned>, start: u32) {
    *i += 1;
    if peek(bytes, *i) == Some(b'|') {
        *i += 1;
        emit(out, Token::PipePipe, start, *i);
    } else {
        emit(out, Token::Pipe, start, *i);
    }
}

/// `<` / `<=` / `<<`.
pub(super) fn scan_lt(bytes: &[u8], i: &mut u32, out: &mut Vec<Spanned>, start: u32) {
    *i += 1;
    if peek(bytes, *i) == Some(b'=') {
        *i += 1;
        emit(out, Token::LtEq, start, *i);
    } else if peek(bytes, *i) == Some(b'<') {
        *i += 1;
        emit(out, Token::ShlShl, start, *i);
    } else {
        emit(out, Token::Lt, start, *i);
    }
}

/// `>` / `>=` / `>>` / `>>>` — greater-than family. Right-shift arms
/// (`>>` / `>>>`) require an extra peek; `>=` and bare `>` are the
/// same shape as `+=` / `+`.
pub(super) fn scan_gt(bytes: &[u8], i: &mut u32, out: &mut Vec<Spanned>, start: u32) {
    *i += 1;
    if peek(bytes, *i) == Some(b'=') {
        *i += 1;
        emit(out, Token::GtEq, start, *i);
    } else if peek(bytes, *i) == Some(b'>') {
        *i += 1;
        if peek(bytes, *i) == Some(b'>') {
            *i += 1;
            emit(out, Token::ShrShrShr, start, *i);
        } else {
            emit(out, Token::ShrShr, start, *i);
        }
    } else {
        emit(out, Token::Gt, start, *i);
    }
}

/// `=` / `==` / `===` / `=>` — assignment / equality / arrow. Three-
/// wide arms (`===`) require an extra peek; the fat-arrow arm (`=>`)
/// keeps parser-side arrow-function detection off the operator hot
/// path.
pub(super) fn scan_eq(bytes: &[u8], i: &mut u32, out: &mut Vec<Spanned>, start: u32) {
    *i += 1;
    if peek(bytes, *i) == Some(b'=') {
        *i += 1;
        if peek(bytes, *i) == Some(b'=') {
            *i += 1;
            emit(out, Token::EqEqEq, start, *i);
        } else {
            // V3-18 m3 — `==` IsLooselyEqual per §7.2.13. Restored
            // from "out-of-scope" 2026-05-10 (test262 100% bar).
            // Emits a new Token::EqEq → BinOp::LooseEq.
            emit(out, Token::EqEq, start, *i);
        }
    } else if peek(bytes, *i) == Some(b'>') {
        *i += 1;
        emit(out, Token::FatArrow, start, *i);
    } else {
        emit(out, Token::Eq, start, *i);
    }
}

/// `!` / `!=` / `!==` — logical not + non-equality.
pub(super) fn scan_bang(bytes: &[u8], i: &mut u32, out: &mut Vec<Spanned>, start: u32) {
    *i += 1;
    if peek(bytes, *i) == Some(b'=') {
        *i += 1;
        if peek(bytes, *i) == Some(b'=') {
            *i += 1;
            emit(out, Token::BangEqEq, start, *i);
        } else {
            // V3-18 m3 — `!=` is `!IsLooselyEqual`.
            emit(out, Token::BangEq, start, *i);
        }
    } else {
        // Unary logical not — used as `!cond`. M1.5.
        emit(out, Token::Bang, start, *i);
    }
}

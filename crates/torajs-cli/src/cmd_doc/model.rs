//! The documentation nodes and how one declaration header becomes one.

use super::scan::Src;

#[derive(Debug, Default, Clone)]
pub(super) struct Node {
    pub kind: &'static str,
    /// empty for `export * from`, which binds no name of its own
    pub name: String,
    pub exported_as: Vec<String>,
    pub line: u32,
    pub col: u32,
    pub doc: Option<String>,
    pub signature: String,
    pub type_params: Vec<String>,
    pub params: Vec<ParamDoc>,
    pub return_type: Option<String>,
    /// a variable's annotation; `None` when the program wrote none
    pub ty: Option<String>,
    pub members: Vec<Member>,
    pub from: Option<String>,
    /// the name a re-export reads in `from`: `*` for a namespace
    pub imported: Option<String>,
    /// the file an `export *` brought the node in from, as shown
    pub defined_in: Option<String>,
    /// a function header's first token and its parameter list's `(`;
    /// a variable's name token
    pub header: (usize, usize),
    /// the statement's tokens
    pub toks: (usize, usize),
    /// the tokens of its signature, where the types it names are read
    pub sig_toks: (usize, usize),
    /// whether a type is known without the checker: one written, one
    /// an initializer's form gives (`simple::infers`), or `void` for a
    /// body that returns no value
    pub has_type: bool,
}

#[derive(Debug, Default, Clone)]
pub(super) struct ParamDoc {
    pub name: String,
    pub ty: Option<String>,
    pub optional: bool,
    pub rest: bool,
    pub has_default: bool,
    /// its tokens: start, past the name (and `?`), end
    pub toks: (usize, usize, usize),
}

#[derive(Debug, Default, Clone)]
pub(super) struct Member {
    pub kind: &'static str,
    pub name: String,
    pub signature: String,
    pub visibility: &'static str,
    pub is_static: bool,
    pub is_abstract: bool,
    pub optional: bool,
    pub doc: Option<String>,
    /// its tokens up to the end of its signature
    pub toks: (usize, usize),
    /// as [`Node::has_type`]
    pub has_type: bool,
    /// a constructor's parameter count
    pub params: usize,
}

/// Words that may open a declaration ahead of its keyword.
const DECL_PREFIX: [&str; 4] = ["declare", "default", "abstract", "async"];

/// The first token of the declaration proper in `i..end`: past
/// `declare` / `default` / `abstract` / `async` (and `const` in front
/// of `enum`).
pub(super) fn keyword_at(src: &Src, i: usize, end: usize) -> usize {
    let mut k = i;
    while k < end && DECL_PREFIX.contains(&src.t(k)) {
        k += 1;
    }
    if src.t(k) == "const" && src.t(k + 1) == "enum" {
        k += 1;
    }
    k
}

/// The type parameter list after the name at `name`, when one follows;
/// returns the list and the token after it.
pub(super) fn type_params(src: &Src, name: usize, end: usize) -> (Vec<String>, usize) {
    if src.t(name + 1) != "<" {
        return (Vec::new(), name + 1);
    }
    let after = src.after_angle(name + 1, end);
    let list = src
        .split_commas(name + 2, after - 1)
        .into_iter()
        .map(|(a, b)| src.slice(a, b))
        .collect();
    (list, after)
}

/// A parameter list's `(` at `open`: the parameters, and the token
/// after its `)`.
pub(super) fn params(src: &Src, open: usize, end: usize) -> (Vec<ParamDoc>, usize) {
    let close = src.after_bracket(open, end);
    let mut out = Vec::new();
    for (a, b) in src.split_commas(open + 1, close - 1) {
        let mut k = a;
        while k + 1 < b
            && matches!(
                src.t(k),
                "public" | "private" | "protected" | "readonly" | "override"
            )
        {
            k += 1;
        }
        let rest = src.t(k) == "...";
        if rest {
            k += 1;
        }
        let name_end = match src.t(k) {
            "{" | "[" => src.after_bracket(k, b),
            _ => k + 1,
        };
        let mut p = ParamDoc {
            name: src.slice(k, name_end),
            rest,
            ..ParamDoc::default()
        };
        let mut m = name_end;
        if src.t(m) == "?" {
            p.optional = true;
            m += 1;
        }
        p.toks = (a, m, b);
        if src.t(m) == ":" {
            let te = src.type_end(m + 1, b, false);
            p.ty = Some(src.slice(m + 1, te));
            m = te;
        }
        p.has_default = m < b && src.t(m) == "=";
        out.push(p);
    }
    (out, close)
}

/// A return annotation after the `)` whose next token is `at`.
pub(super) fn return_type(src: &Src, at: usize, end: usize) -> (Option<String>, usize) {
    if src.t(at) != ":" {
        return (None, at);
    }
    let te = src.type_end(at + 1, end, true);
    (Some(src.slice(at + 1, te)), te)
}

/// A function header starting at `head` (its `function`, or `async`
/// before it): the node without name, doc or location.
pub(super) fn function_node(src: &Src, head: usize, end: usize) -> Node {
    let mut k = head;
    while k < end && src.t(k) != "function" {
        k += 1;
    }
    k += 1;
    let generator = src.t(k) == "*";
    if generator {
        k += 1;
    }
    let name = if src.t(k) == "(" || src.t(k) == "<" {
        k -= 1;
        "default".to_string()
    } else {
        src.t(k).to_string()
    };
    let (type_params, open) = type_params(src, k, end);
    let (params, after) = params(src, open, end);
    let (return_type, sig_end) = return_type(src, after, end);
    let has_type = return_type.is_some() || void_body(src, sig_end, end, generator);
    Node {
        kind: "function",
        name,
        signature: src.slice(head, sig_end),
        type_params,
        params,
        return_type,
        header: (head, open),
        sig_toks: (head, sig_end),
        has_type,
        ..Node::default()
    }
}

/// Whether a body opens at `at` and returns no value, so returns
/// `void` (a generator returns its iterator).
pub(super) fn void_body(src: &Src, at: usize, end: usize, generator: bool) -> bool {
    !generator
        && src.t(at) == "{"
        && !super::simple::returns_value(src, at, src.after_bracket(at, end))
}

/// The `{` opening the body of the class / interface / enum whose
/// keyword is at `kw`.
pub(super) fn body_open(src: &Src, kw: usize, end: usize) -> usize {
    let mut k = kw + 1;
    while k < end {
        match src.t(k) {
            "{" => return k,
            "<" => k = src.after_angle(k, end),
            "(" | "[" => k = src.after_bracket(k, end),
            _ => k += 1,
        }
    }
    end
}

/// A class, interface or enum whose keyword is at `kw`.
pub(super) fn body_node(src: &Src, head: usize, kw: usize, end: usize) -> Node {
    let kind = match src.t(kw) {
        "class" => "class",
        "interface" => "interface",
        _ => "enum",
    };
    let named = !matches!(src.t(kw + 1), "{" | "<" | "extends" | "implements");
    let (name, name_at) = if named {
        (src.t(kw + 1).to_string(), kw + 1)
    } else {
        ("default".to_string(), kw)
    };
    let (type_params, _) = if named {
        type_params(src, name_at, end)
    } else {
        (Vec::new(), kw + 1)
    };
    let open = body_open(src, kw, end);
    let close = src.after_bracket(open, end).saturating_sub(1);
    Node {
        kind,
        name,
        signature: src.slice(head, open),
        type_params,
        members: super::members::members(src, kind, open, close),
        sig_toks: (head, open),
        ..Node::default()
    }
}

/// `type X<T> = …` at `kw`.
pub(super) fn type_alias_node(src: &Src, head: usize, kw: usize, end: usize) -> Node {
    let mut stop = end;
    while stop > kw && src.t(stop - 1) == ";" {
        stop -= 1;
    }
    let (type_params, _) = type_params(src, kw + 1, end);
    Node {
        kind: "typeAlias",
        name: src.t(kw + 1).to_string(),
        signature: src.slice(head, stop),
        type_params,
        sig_toks: (head, stop),
        ..Node::default()
    }
}

/// The declarator `name` of the `let` / `const` / `var` whose keyword
/// is at `kw`.
pub(super) fn variable_node(src: &Src, kw: usize, end: usize, name: &str) -> Option<Node> {
    let at = (kw + 1..end).find(|&k| src.t(k) == name)?;
    let mut sig_toks = (at, at + 1);
    let ty = (src.t(at + 1) == ":").then(|| {
        let te = src.type_end(at + 2, end, false);
        sig_toks.1 = te;
        src.slice(at + 2, te)
    });
    let signature = match &ty {
        Some(t) => format!("{} {name}: {t}", src.t(kw)),
        None => format!("{} {name}", src.t(kw)),
    };
    Some(Node {
        kind: "variable",
        name: name.to_string(),
        signature,
        ty,
        header: (at, at),
        sig_toks,
        ..Node::default()
    })
}

use super::*;
use alloc::vec;

fn s(x: &str) -> Value {
    Value::String(JsonString::from(x))
}

#[test]
fn scalars() {
    assert_eq!(parse(" null ").unwrap(), Value::Null);
    assert_eq!(parse("true").unwrap(), Value::Bool(true));
    assert_eq!(parse("-0.5e+3").unwrap(), Value::Number("-0.5e+3".into()));
    assert_eq!(
        parse(r#""a\"\\\/\b\f\n\r\t""#).unwrap(),
        s("a\"\\/\u{8}\u{c}\n\r\t")
    );
    assert_eq!(parse(r#""\u00e9\ud83d\ude00é""#).unwrap(), s("é😀é"));
}

#[test]
fn object_order_and_duplicates() {
    // JSON.parse('{"b":1,"a":2,"b":3}') has keys b, a and b === 3
    let v = parse(r#"{"b":1,"a":2,"b":3}"#).unwrap();
    let o = v.as_object().unwrap();
    assert_eq!(o.keys().collect::<Vec<_>>(), ["b", "a"]);
    assert_eq!(o.get("b"), Some(&Value::Number("3".into())));
    assert_eq!(o.len(), 2);
}

#[test]
fn nested() {
    let v = parse(r#"[{"x":[]},{}]"#).unwrap();
    let Value::Array(items) = &v else { panic!() };
    assert_eq!(items.len(), 2);
    assert_eq!(items[1], Value::Object(Object::default()));
    assert_eq!(
        parse("[[]]").unwrap(),
        Value::Array(vec![Value::Array(vec![])])
    );
}

#[test]
fn errors() {
    let kind = |t: &str| parse(t).unwrap_err().kind();
    assert_eq!(kind(""), JsonErrorKind::UnexpectedEnd);
    assert_eq!(kind("[1,]"), JsonErrorKind::UnexpectedByte);
    assert_eq!(kind("{\"a\":1,}"), JsonErrorKind::UnexpectedByte);
    assert_eq!(kind("01"), JsonErrorKind::TrailingCharacters);
    assert_eq!(kind("1."), JsonErrorKind::InvalidNumber);
    assert_eq!(kind("-"), JsonErrorKind::InvalidNumber);
    assert_eq!(kind("\"\\x\""), JsonErrorKind::InvalidEscape);
    assert_eq!(kind("\"\\ud800\\u12\""), JsonErrorKind::InvalidEscape);
    assert_eq!(kind("\"a\nb\""), JsonErrorKind::ControlCharacter);
    assert_eq!(kind("{\"a\" 1}"), JsonErrorKind::UnexpectedByte);
    assert_eq!(kind("[1"), JsonErrorKind::UnexpectedEnd);
    assert_eq!(kind("nul"), JsonErrorKind::UnexpectedByte);
    assert_eq!(kind("'a'"), JsonErrorKind::UnexpectedByte);
}

/// The WTF-8 bytes of the string `text` parses to.
fn wtf8(text: &str) -> Vec<u8> {
    match parse(text).unwrap() {
        Value::String(ref s) => s.as_wtf8_bytes().to_vec(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn unpaired_surrogates_are_kept() {
    // JSON.parse('"\\ud800"').length === 1, as are the other three
    assert_eq!(wtf8(r#""\ud800""#), b"\xed\xa0\x80");
    assert_eq!(wtf8(r#""\udc00x""#), b"\xed\xb0\x80x");
    // a high surrogate before a non-surrogate escape stays unpaired and
    // the escape after it still decodes
    assert_eq!(wtf8(r#""\ud800\u0041""#), b"\xed\xa0\x80A");
    // low then high is two unpaired units, never a pair
    assert_eq!(wtf8(r#""\udc00\ud800""#), b"\xed\xb0\x80\xed\xa0\x80");
    // an escaped pair is one supplementary character
    assert_eq!(wtf8(r#""\ud83d\ude00""#), "😀".as_bytes());
    let v = parse(r#"{"\ud800": "\udfff"}"#).unwrap();
    let (k, val) = v.as_object().unwrap().iter().next().unwrap();
    assert_eq!(k.as_str(), None);
    assert_eq!(k.to_string_lossy(), "\u{fffd}");
    assert_eq!(val.as_str(), None);
    assert!(v.as_object().unwrap().get("\u{fffd}").is_none());
}

#[test]
fn nesting_has_no_depth_limit() {
    let n = 1_000_000;
    let deep = "[".repeat(n) + &"]".repeat(n);
    let mut v = parse(&deep).unwrap();
    let mut depth = 1;
    while let Value::Array(items) = &mut v {
        let Some(inner) = items.pop() else { break };
        v = inner;
        depth += 1;
    }
    assert_eq!(depth, n);
    let deep_obj = "{\"a\":".repeat(n) + "1" + &"}".repeat(n);
    assert!(parse(&deep_obj).is_ok());
    assert_eq!(
        parse(&("[".repeat(n) + &"]".repeat(n - 1)))
            .unwrap_err()
            .kind(),
        JsonErrorKind::UnexpectedEnd
    );
}

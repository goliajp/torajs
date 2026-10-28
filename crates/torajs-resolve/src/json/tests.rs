use super::*;
use alloc::vec;

fn s(x: &str) -> Value {
    Value::String(String::from(x))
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
    let Value::Array(items) = v else { panic!() };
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
    assert_eq!(kind("\"\\ud800\""), JsonErrorKind::LoneSurrogate);
    assert_eq!(kind("\"\\udc00\""), JsonErrorKind::LoneSurrogate);
    assert_eq!(kind("\"a\nb\""), JsonErrorKind::ControlCharacter);
    assert_eq!(kind("{\"a\" 1}"), JsonErrorKind::UnexpectedByte);
    assert_eq!(kind("[1"), JsonErrorKind::UnexpectedEnd);
    assert_eq!(kind("nul"), JsonErrorKind::UnexpectedByte);
    assert_eq!(kind("'a'"), JsonErrorKind::UnexpectedByte);
}

#[test]
fn depth_limit() {
    let ok = "[".repeat(MAX_DEPTH) + &"]".repeat(MAX_DEPTH);
    assert!(parse(&ok).is_ok());
    let deep = "[".repeat(MAX_DEPTH + 1) + &"]".repeat(MAX_DEPTH + 1);
    assert_eq!(parse(&deep).unwrap_err().kind(), JsonErrorKind::TooDeep);
}

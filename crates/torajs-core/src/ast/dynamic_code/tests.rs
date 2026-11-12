use super::may_reach_code_values;

fn reaches(src: &str) -> bool {
    let tokens = crate::lexer::tokenize(src).expect("tokenize");
    let ast = crate::parser::parse(src, &tokens).expect("parse");
    may_reach_code_values(&ast)
}

#[test]
fn spelled_keys_and_numbers_stay_closed() {
    assert!(!reaches(
        "const xs = [1, 2]\nconsole.log(xs[0], xs.length)\n"
    ));
    assert!(!reaches("const o = { k: 1 }\nconsole.log(o.k, o[\"k\"])\n"));
    assert!(!reaches(
        "class A { constructor() {} }\nconsole.log(new A())\n"
    ));
}

#[test]
fn every_road_to_a_code_value_opens() {
    let open = [
        "const s = String(1)\neval(s)\n",
        "const s = String(1)\nFunction(s)\n",
        "const f = function () {}\nconsole.log(f.constructor)\n",
        "const f = function () {}\nconst { constructor: C } = f\nconsole.log(C)\n",
        "const f: any = function () {}\nconst k = String(1)\nconsole.log(f[k])\n",
        "const g: any = globalThis\nconsole.log(g[\"eval\"])\n",
        "const f = function () {}\nconsole.log(Reflect.ownKeys(f))\n",
        "const f = function () {}\nconsole.log(Object.getOwnPropertyDescriptors(f))\n",
        "const o: any = Object\nconsole.log(o[\"getOwnPropertyDescriptor\"])\n",
    ];
    for src in open {
        assert!(reaches(src), "{src}");
    }
}

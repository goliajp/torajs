class A__b { c(): number { return 2; } d__e(x: number = 5): number { return x; } static s__t(): number { return 9; } }
class K extends A__b { c(): number { return 3; } }
const xs: A__b[] = [new A__b(), new K()];
console.log(xs.map((x) => x.c()).join(","), new A__b().d__e(), new K().d__e(1), A__b.s__t());

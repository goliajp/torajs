// A required boolean override in a hierarchy whose generator, async
// generator and async rows also override a defaulted base parameter:
// those rows still take the booleans passed through the base, and a
// plain row beside them sees `undefined` when the argument is left
// out. The same holds for a method of a generic class.
class A {
  *gen(flag: boolean = true): Generator<string> {
    yield "A " + String(flag);
  }
  async *agen(flag: boolean = true): AsyncGenerator<string> {
    yield "A " + String(flag);
  }
  async am(flag: boolean = true): Promise<string> {
    return "A " + String(flag);
  }
  m(flag: boolean = true): string {
    return "A " + String(flag);
  }
}
class B extends A {
  *gen(flag: boolean): Generator<string> {
    yield "B " + typeof flag + " " + String(flag);
    yield "B " + (flag === undefined);
  }
  async *agen(flag: boolean): AsyncGenerator<string> {
    yield "B " + typeof flag + " " + String(flag);
  }
  async am(flag: boolean): Promise<string> {
    return "B " + typeof flag + " " + String(flag);
  }
  m(flag: boolean): string {
    return "B " + typeof flag + " " + String(flag);
  }
}

class G<T> {
  m(v: T, flag: boolean = true): string {
    return "G " + String(v) + " " + String(flag);
  }
}
class H<T> extends G<T> {
  m(v: T, flag: boolean): string {
    return "H " + String(v) + " " + typeof flag + " " + String(flag);
  }
}

async function main(): Promise<void> {
  const xs: A[] = [new A(), new B()];
  for (const a of xs) {
    for (const s of a.gen(false)) console.log(s);
    for (const s of a.gen(true)) console.log(s);
    for await (const s of a.agen(false)) console.log(s);
    for await (const s of a.agen(true)) console.log(s);
    console.log(await a.am(false), "|", await a.am(true));
    console.log(a.m(), "|", a.m(false), "|", a.m(true));
  }
  const g: G<number> = new H<number>();
  console.log(g.m(1));
  console.log(g.m(2, false));
  console.log(g.m(3, true));
  const gg: G<number> = new G<number>();
  console.log(gg.m(4), "|", gg.m(5, false));
}
main();

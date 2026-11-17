// A regex literal that outlives its function: captured by a closure,
// returned, stored in containers, boxed to any.

function maker(): (s: string) => boolean {
  const r = /k+/g;
  return (s: string) => r.test(s);
}

function direct(): RegExp {
  return /d(e)/g;
}

const arrow = (): RegExp => /w/y;

function pick(c: boolean): RegExp {
  return c ? /p/ : /q/;
}

function stash(): { re: RegExp; list: RegExp[]; boxed: any } {
  const list: RegExp[] = [];
  list.push(/l/g);
  const boxed: any = /z+/;
  return { re: /o/g, list: list, boxed: boxed };
}

function text(): string {
  return String(/s\/t/g) + "|" + ("" + /plus/i) + "|" + `${/tpl/m}`;
}

const fns: ((s: string) => boolean)[] = [];
for (let i = 0; i < 3; i = i + 1) fns.push(maker());
for (let i = 0; i < 3; i = i + 1) {
  console.log(fns[i]("kk"), fns[i]("kk"), fns[0]("k"));
  const d = direct();
  console.log(d.exec("de")?.[1], d.lastIndex, arrow().sticky, pick(i === 0).source);
  const st = stash();
  console.log(st.re.test("oo"), st.re.lastIndex, st.list[0].source, st.boxed.test("zz"));
  console.log(text());
}

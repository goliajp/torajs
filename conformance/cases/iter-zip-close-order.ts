// Iterator.zip closes its open iterators last to first, and the first
// throw of a close sequence is the one that propagates
class First extends Error {}
class Second extends Error {}

function column(log: string[], name: string, onReturn: () => void): any {
  let n = 0;
  return {
    next() {
      log.push(name + " next");
      n++;
      return { done: false, value: name + n };
    },
    return() {
      log.push(name + " return");
      onReturn();
      return {};
    },
  };
}

function show(label: string, f: () => void) {
  try {
    f();
    console.log(label, "no throw");
  } catch (e) {
    console.log(label, (e as any).constructor.name);
  }
}

// return() after one row: c then b then a; b's throw wins over a's
{
  const log: string[] = [];
  const it = Iterator.zip([
    column(log, "a", () => {
      throw new Second();
    }),
    column(log, "b", () => {
      throw new First();
    }),
    column(log, "c", () => {}),
  ]);
  console.log(JSON.stringify(it.next().value));
  show("return", () => it.return());
  console.log(log.join(","));
}

// a column whose next() throws: the others close last to first and the
// step's own throw survives their throwing returns
{
  const log: string[] = [];
  const bad = {
    next() {
      log.push("bad next");
      throw new First();
    },
    return() {
      log.push("bad return");
      return {};
    },
  };
  const it = Iterator.zip([
    column(log, "a", () => {
      throw new Second();
    }),
    bad,
    column(log, "c", () => {
      throw new Second();
    }),
  ]);
  show("step", () => it.next());
  console.log(log.join(","));
}

// shortest: the first column to finish closes the rest, last to first
{
  const log: string[] = [];
  const it = Iterator.zip([[1], column(log, "b", () => {}), column(log, "c", () => {})]);
  console.log(JSON.stringify([...it]));
  console.log(log.join(","));
}

// an element that cannot be opened closes the opened ones, then the input
{
  const log: string[] = [];
  const els = [column(log, "a", () => {}), column(log, "b", () => {}), 42];
  let i = 0;
  const input = {
    [Symbol.iterator]() {
      return {
        next() {
          return i < els.length ? { done: false, value: els[i++] } : { done: true, value: undefined };
        },
        return() {
          log.push("input return");
          return {};
        },
      };
    },
  };
  show("open", () => Iterator.zip(input as any));
  console.log(log.join(","));
}

// primitives are not iterators, and an object without @@iterator is not iterable
show("symbol element", () => Iterator.zip([Symbol("s") as any]));
show("string element", () => Iterator.zip(["ab" as any]));
show("plain iterables", () => Iterator.zip({} as any));
show("plain padding", () => Iterator.zip([], { mode: "longest", padding: {} } as any));

// longest: the padding iterator is opened even with no inputs, and closed
// when it still had values left
{
  const log: string[] = [];
  const padding = {
    [Symbol.iterator]() {
      log.push("padding open");
      return {
        next() {
          log.push("padding next");
          return { done: false, value: "p" };
        },
        return() {
          log.push("padding return");
          return {};
        },
      };
    },
  };
  Iterator.zip([], { mode: "longest", padding } as any);
  const rows = Iterator.zip([[1, 2], [3]], { mode: "longest", padding } as any);
  console.log(JSON.stringify([...rows]));
  console.log(log.join(","));
}

// next is read once per iterator, when it is opened
{
  let reads = 0;
  let n = 0;
  const it = {
    get next() {
      reads++;
      return () => (n < 3 ? { done: false, value: n++ } : { done: true, value: undefined });
    },
  };
  console.log(JSON.stringify([...Iterator.zip([it, [7, 8, 9]])]), reads);
}

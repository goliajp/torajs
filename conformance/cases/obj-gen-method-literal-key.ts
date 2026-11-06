// a generator method in an object literal may take a string or numeric
// literal as its key, sync or async, as well as a computed one
const k = "comp";
const o: any = {
  *"str key"() {
    yield 1;
    yield 2;
  },
  *1() {
    yield 10;
  },
  *0x10() {
    yield 16;
  },
  async *am() {
    yield 5;
  },
  async *[k]() {
    yield 7;
  },
  async *"as key"() {
    yield 8;
  },
  async *2.5() {
    yield 9;
  },
};
console.log(o["str key"].name, [...o["str key"]()].join(","));
console.log(o[1].name, [...o[1]()].join(","));
console.log(o[16].name, [...o[16]()].join(","));
console.log(o.am.name, o.comp.name, o["as key"].name, o["2.5"].name);
console.log(Object.keys(o).join("|"));
(async () => {
  for await (const v of o.am()) console.log("am", v);
  for await (const v of o.comp()) console.log("comp", v);
  for await (const v of o["as key"]()) console.log("as", v);
  for await (const v of o[2.5]()) console.log("2.5", v);
})();

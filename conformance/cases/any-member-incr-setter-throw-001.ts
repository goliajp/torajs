// ++ / -- on a member of an any receiver whose accessor setter throws:
// the catch sees the thrown value, the property keeps what the getter
// answers, and when the setter accepts, the update answers per prefix /
// postfix with the stepped value stored
function make(init: any): any {
  let cur: any = init
  let fail = true
  return {
    get p() { return cur },
    set p(v: any) {
      if (fail) throw { why: "no", got: typeof v === "bigint" ? v + "n" : v }
      cur = v
    },
    open() { fail = false },
  }
}

function run(label: string, init: any) {
  const o = make(init)
  for (const f of ["post++", "pre++", "post--", "pre--"]) {
    try {
      let r: any
      if (f === "post++") r = o.p++
      else if (f === "pre++") r = ++o.p
      else if (f === "post--") r = o.p--
      else r = --o.p
      console.log(label, f, "answered", r)
    } catch (e: any) {
      console.log(label, f, "caught", e.why, String(e.got))
    }
  }
  console.log(label, "after throws", String(o.p))
  o.open()
  const a = o.p++
  console.log(label, "post answer", String(a), "now", String(o.p))
  const b = ++o.p
  console.log(label, "pre answer", String(b), "now", String(o.p))
  const c = o.p--
  console.log(label, "post dec answer", String(c), "now", String(o.p))
}

run("bigint", 10n)
run("string", "7")
run("object", { valueOf() { return 3n } })
run("number", 1.5)

// an owned receiver (a fresh object from a call) and a thrown primitive
function fresh(): any {
  return { get q() { return 40n }, set q(_v: any) { throw 7 } }
}
try {
  fresh().q++
} catch (e) {
  console.log("fresh post caught", e)
}
try {
  ++fresh().q
} catch (e) {
  console.log("fresh pre caught", e)
}

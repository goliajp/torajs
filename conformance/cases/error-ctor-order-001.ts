// §20.5.1.1 Error ( message [ , options ] ) — the observable steps run
// in spec order: ToString(message) (step 3.a), then InstallErrorCause
// (step 4: HasProperty(options, "cause"), then Get). A throw from any
// of them stops construction there, and the later steps never run.

const log: string[] = []

const msg = {
  toString() {
    log.push("toString")
    return "from-toString"
  },
  valueOf() {
    log.push("valueOf")
    return "from-valueOf"
  },
}

const opts = {
  get cause() {
    log.push("get cause")
    return "c"
  },
}

const e = new Error(msg as any, opts)
console.log(e.message)
console.log(String(e.cause))
console.log(log.join(","))

// ToString throws: the cause getter never runs
log.length = 0
const bad = {
  toString() {
    log.push("toString")
    throw new RangeError("no message")
  },
}
try {
  new Error(bad as any, opts)
  console.log("not thrown")
} catch (err) {
  console.log((err as Error).name, (err as Error).message)
}
console.log(log.join(","))

// the cause getter throws: the construction throws that error
log.length = 0
const badOpts = {
  get cause(): string {
    log.push("get cause")
    throw new TypeError("no cause")
  },
}
try {
  new TypeError("m", badOpts)
  console.log("not thrown")
} catch (err) {
  console.log((err as Error).name, (err as Error).message)
}
console.log(log.join(","))

// a Symbol message is the §7.1.17 ToString TypeError
try {
  new Error(Symbol("s") as any)
  console.log("not thrown")
} catch (err) {
  console.log(err instanceof TypeError)
}

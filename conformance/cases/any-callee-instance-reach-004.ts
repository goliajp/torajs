// an instance assigned to an any binding inside a closure reaches any
class W { m(x: number): string { return typeof x } }
let sink: any = 0
const w = new W()
console.log(w.m(1))
const put = () => { sink = w }
put()
console.log(sink.m("s"))
class Y { m(x: number): string { return typeof x } }
function keep(): () => any {
  let box: any = 0
  const y = new Y()
  console.log(y.m(2))
  const set = () => { box = y }
  set()
  return () => box
}
console.log(keep()().m("s"))

function f():void{throw new Error("boom")} try {class D {[f()]=3} console.log(new D())} catch(e){console.log("caught")}

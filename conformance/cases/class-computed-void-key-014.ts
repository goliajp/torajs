class C { static key=9; static f(){class D {[console.log(this.key)]=3} console.log(JSON.stringify(new D()))} } C.f();

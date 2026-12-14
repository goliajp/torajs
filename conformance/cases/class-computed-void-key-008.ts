function f():void{console.log("effect");} class C { [f()]=3 } console.log(JSON.stringify(new C()));

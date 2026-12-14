const f:()=>void=()=>42; class C { [f()]=3 } console.log(JSON.stringify(new C()));

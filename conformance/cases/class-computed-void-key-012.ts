class C { [console.log("left")]=1; [(console.log("right"),0)]=2; } console.log(JSON.stringify(new C()));

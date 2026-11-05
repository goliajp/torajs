console.log("tla before");
await Promise.resolve(0);
throw new Error("boom");

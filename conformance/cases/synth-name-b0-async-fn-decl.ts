async function f(): Promise<number> { return 1; }
function __async_resume_f(): string { return "user"; }
f().then((v) => console.log(__async_resume_f(), v));

class ErrorEvent { tag(): string { return "user"; } }
const __ErrorEvent: number = 7;
console.log(new ErrorEvent().tag(), __ErrorEvent);

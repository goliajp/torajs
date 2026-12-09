class PromiseRejectionEvent { tag(): string { return "user"; } }
const __PromiseRejectionEvent: number = 7;
console.log(new PromiseRejectionEvent().tag(), __PromiseRejectionEvent);

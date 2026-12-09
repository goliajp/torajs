class MessageEvent { tag(): string { return "user"; } }
const __MessageEvent: number = 7;
console.log(new MessageEvent().tag(), __MessageEvent);

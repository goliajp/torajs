class MessagePort { tag(): string { return "user"; } }
const __MessagePort: number = 7;
console.log(new MessagePort().tag(), __MessagePort);

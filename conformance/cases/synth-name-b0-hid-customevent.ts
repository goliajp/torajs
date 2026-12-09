class CustomEvent { tag(): string { return "user"; } }
const __CustomEvent: number = 7;
console.log(new CustomEvent().tag(), __CustomEvent);

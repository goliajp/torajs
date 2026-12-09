class Event { tag(): string { return "user"; } }
const __Event: number = 7;
console.log(new Event().tag(), __Event);

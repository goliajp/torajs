class DOMException { tag(): string { return "user"; } }
const __DOMException: number = 7;
console.log(new DOMException().tag(), __DOMException);

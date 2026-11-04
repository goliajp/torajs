// A program that declares its own DOMException keeps it; what
// crypto.getRandomValues throws is still the host's DOMException.
class DOMException {
  label(): string {
    return "mine";
  }
}
console.log(new DOMException().label());
try {
  crypto.getRandomValues(new Float64Array(2));
} catch (e: any) {
  console.log(e.name, e.code, e instanceof DOMException, e instanceof Error);
  console.log(Object.prototype.toString.call(e));
}

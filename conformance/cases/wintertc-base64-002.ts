// btoa alone: the program that never reads atob still encodes and
// throws its InvalidCharacterError.
console.log(btoa("torajs"));
try {
  btoa("中");
} catch (e: any) {
  console.log(e.name, e instanceof DOMException);
}

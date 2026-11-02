// Two unrelated classes declaring the same method name (the sibling
// lane), each reading argument values.
class Cat {
  speak(a: string) {
    let s = "cat " + arguments.length;
    for (let i = 0; i < arguments.length; i++) s += " " + arguments[i];
    return s + " a=" + a;
  }
}
class Dog {
  speak(a: string) {
    let s = "dog " + arguments.length;
    for (let i = 0; i < arguments.length; i++) s += " " + arguments[i];
    return s + " a=" + a;
  }
}
const c = new Cat();
const d = new Dog();
console.log(c.speak("x"));
console.log(c.speak("x", "y", "z"));
console.log(d.speak("p", "q"));
console.log(d.speak("p"));
const pets: (Cat | Dog)[] = [c, d];
for (const p of pets) {
  console.log(p.speak("m", "n"));
  console.log(p.speak("m"));
}

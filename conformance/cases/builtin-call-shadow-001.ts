// a call of a name imported from a built-in module reaches the module's
// function only where the reference resolves to the import binding: a
// nested function declaration or a class method parameter of the same
// name is its own binding
import { existsSync } from "fs";

function viaNested(): boolean {
  function existsSync(p: string): boolean {
    return false;
  }
  return existsSync("/");
}

class A {
  m(existsSync: (p: string) => boolean): boolean {
    return existsSync("/");
  }
}

console.log(existsSync("/"));
console.log(viaNested());
console.log(new A().m((p: string) => false));

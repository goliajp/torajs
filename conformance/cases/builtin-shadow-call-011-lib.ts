export class URL {
  pathname = "lib";
  constructor(public s: string) {}
}
export class TextEncoder {
  encode(s: string) {
    return "lib:" + s;
  }
}

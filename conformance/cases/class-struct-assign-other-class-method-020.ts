// A method the program names with a leading `__`, which another
// class admitted into the class type provides as a field, runs the
// instance's own member.
class N {
  x = 1;
  __x(): number {
    return this.x + 100;
  }
}
class P {
  x = 2;
  __x = (): number => 7;
}
const ns: N[] = [new N(), new P()];
for (const n of ns) console.log("dunder", n.__x());

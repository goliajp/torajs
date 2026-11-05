// a class of the program owning a method that process also has, alone or
// beside another class owning it, does not take the call on process
class Dir {
  cwd(): string {
    return "dir";
  }
}
class Sink {
  write(s: string): boolean {
    return process.stdout.write("sink: " + s);
  }
}
class Log {
  write(s: string): boolean {
    return process.stderr.write(s);
  }
}
console.log(new Dir().cwd(), process.cwd().length > 0);
new Sink().write("one\n");
process.stdout.write("two\n");

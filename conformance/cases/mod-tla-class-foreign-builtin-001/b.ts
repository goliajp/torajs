// a module-level `Map` of b's own: no other module sees it
class Map {
  kind(): string {
    return "b's Map";
  }
}
export const fromB: string = new Map().kind();

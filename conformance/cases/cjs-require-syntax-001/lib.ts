export function load(): string {
  if (typeof require === "function") {
    try {
      require("./bad.cjs");
    } catch (e) {
      return (e as Error).name;
    }
  }
  return "no require";
}

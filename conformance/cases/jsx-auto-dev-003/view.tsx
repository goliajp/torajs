// No pragma at all: the automatic runtime from `react`, which here is
// a local ES-module package under node_modules.
export function view(items: string[]): any {
  return (
    <ul className="list">
      {items.map((s) => (
        <li key={s}>{s}</li>
      ))}
    </ul>
  );
}

export function frag(): any {
  return <>only</>;
}

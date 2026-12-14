// `void` in a module answers undefined whatever the entry module binds under that name
export const probe = (x: any): any => void x.y;
export function viaFn(x: any): any {
  return void x.y;
}

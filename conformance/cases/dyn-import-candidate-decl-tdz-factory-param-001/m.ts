function early(__new_ReferenceError: any): any { return x; }
try { console.log(early((m: string) => 'fake')); } catch (e: any) { console.log("threw", e && e.constructor && e.constructor.name); }
export let x: number = 1;
try { console.log(early(0)); } catch (e: any) { console.log("threw", e && e.constructor && e.constructor.name); }

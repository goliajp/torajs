export const createEmitter = () => ({
  events: {},
  emit(k: string, v: number) {
    const cbs = this.events[k] || [];
    for (let i = 0; i < cbs.length; i++) cbs[i](v);
  },
  on(k: string, cb: (v: number) => void) {
    (this.events[k] ||= []).push(cb);
    return () => {
      this.events[k] = this.events[k]?.filter((i: (v: number) => void) => cb !== i);
    };
  },
});

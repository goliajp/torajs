import defer * as me from "./selfish.ts";

export let seen = "none";

try {
  me.seen;
  seen = "read";
} catch (e) {
  seen = e instanceof TypeError ? "TypeError" : "other";
}

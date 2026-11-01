import { greet as hi, shout } from "pkg";

export const h = () => hi("helper") + " " + shout("loud");

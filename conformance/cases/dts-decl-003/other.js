import { greet } from "pkg";

export const other = () => greet() + " / " + greet(3);

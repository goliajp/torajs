// every other binding form that can take the imported name keeps its
// own meaning (§14.15 catch parameter, §15.3 arrow parameters, §14.3
// lexical and var declarations, destructuring patterns, object-literal
// method parameters); the import binding still answers outside them
import { existsSync } from "fs";

const no = (p: string): boolean => false;

function viaCatch(): boolean {
  try {
    throw no;
  } catch (existsSync) {
    return existsSync("/");
  }
}

const viaArrow = (existsSync: (p: string) => boolean): boolean => existsSync("/");

function viaBlock(): boolean {
  {
    const existsSync = no;
    return existsSync("/");
  }
}

function viaVar(): boolean {
  if (no("/") === false) {
    var existsSync = no;
  }
  return existsSync("/");
}

function viaPattern(): boolean {
  const { existsSync } = { existsSync: no };
  return existsSync("/");
}

const o = {
  m(existsSync: (p: string) => boolean): boolean {
    return existsSync("/");
  },
};

console.log(viaCatch(), viaArrow(no), viaBlock(), viaVar(), viaPattern(), o.m(no));
console.log(existsSync("/"));

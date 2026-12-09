function f(): string {
  enum E { A, B }
  const __enum_E_0 = "u0", __enum_E_1 = "u1", __enum_E_2 = "u2", __enum_E_3 = "u3";
  return __enum_E_0 + __enum_E_1 + __enum_E_2 + __enum_E_3 + E.B;
}
console.log(f());

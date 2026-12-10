// expect: total=3 functions=2 f=1 g=1 <module>=1
// rules: structural
if (true) { }                                       // unidad <module>: +1

export function f(c) { if (c) { } }                 // +1

export const g = (x) => x ? 1 : 0;                  // unidad llamada g: +1

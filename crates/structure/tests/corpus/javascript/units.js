// expect: total=7 functions=7 gen=1 h=1 named=1 k=1 m=1 f=1 free=1
// rules: structural nesting
function* gen(c) { if (c) { yield 1; } }                  // +1
const h = function* (c) { if (c) { } };                   // unidad llamada h: +1
const q = function named(c) { if (c) { } };               // unidad llamada por su propio nombre: +1
const o = {
  m(c) { if (c) { } },                                    // +1
  k: (c) => { if (c) { } },                               // unidad llamada k: +1
};
class C { static f = (c) => { if (c) { } }; }             // +1
function free(c) { if (c) { } }                           // +1

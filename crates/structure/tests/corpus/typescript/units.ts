// expect: total=15 functions=14 a=1 b=3 constructor=1 f=1 m=1 k=1 free=1 g=1 gen=1 e=1 exports.x=1 h=1 named=1
// rules: structural nesting
class S {
  a(c: boolean) { if (c) { } }                      // +1
  b(c: boolean) { if (c) { if (c) { } } }           // +1 +2
  get v(): number { return 1; }                     // una unidad sin valor
  constructor(c: boolean) { if (c) { } }            // +1
  static f = (c: boolean) => { if (c) { } };        // unidad llamada f: +1
}
const o = {
  m(c: boolean) { if (c) { } },                     // +1
  k: (c: boolean) => { if (c) { } },                // unidad llamada k: +1
};
function free(c: boolean) { if (c) { } }            // +1
const g = (c: boolean) => { if (c) { } };           // unidad llamada g: +1
function* gen(c: boolean) { if (c) { yield 1; } }   // +1
const e = function (c: boolean) { if (c) { } };     // unidad llamada e: +1
exports.x = function (c: boolean) { if (c) { } };   // unidad llamada exports.x: +1
const h = function* (c: boolean) { if (c) { } };   // unidad llamada h: +1
const q = function named(c: boolean) { if (c) { } };   // unidad llamada por su propio nombre: +1

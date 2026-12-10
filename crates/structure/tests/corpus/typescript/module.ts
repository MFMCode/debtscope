// expect: total=4 functions=3 f=1 g=1 <module>=1 <anonymous>=1
// rules: structural
if (true) { }                                   // unidad <module>: +1

function f(c: boolean) { if (c) { } }           // +1

const g = (x: boolean) => x ? 1 : 0;            // una flecha de nivel superior es una unidad llamada g: +1

(function () { if (true) { } })();              // una función sin nombre: <anonymous>, +1

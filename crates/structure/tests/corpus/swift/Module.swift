// expect: total=3 functions=2 f=1 g=1 <module>=1
// rules: structural
if true { }                                     // código de nivel superior: unidad <module>, +1

func f(_ c: Bool) { if c { } }                  // +1

let g = { (x: Bool) in x ? 1 : 0 }              // un cierre de nivel superior es una unidad llamada g: +1

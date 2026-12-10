// expect: total=10 functions=5 plain=2 in_if=4 pure=0 chained=2 outerFn=2
// rules: nested_functions nesting no_count
function plain(c: boolean) { const r = () => { if (c) { } }; }      // la flecha sube el nivel: if +2

function in_if(c: boolean) {
  if (c) {                                                          // +1
    const r = () => { if (c) { } };                                 // if +3
  }
}

function pure(xs: number[]): number[] { return xs.map((x) => x * 2); }

function chained(c: boolean) {
  const f = function (x: boolean) { if (x) { } };                   // +2
  const g = (x: number) => x + 1;                                   // 0
}

function outerFn(c: boolean) {
  function inner(x: boolean) { if (x) { } }                         // +2
}

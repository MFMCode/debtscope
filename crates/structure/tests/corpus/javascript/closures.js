// expect: total=6 functions=3 plain=2 in_if=4 pure=0
// rules: nested_functions nesting
function plain(c) { const r = () => { if (c) { } }; }      // la flecha sube el nivel: if +2

function in_if(c) {
  if (c) {                                                 // +1
    const r = () => { if (c) { } };                        // if +3
  }
}

function pure(xs) { return xs.map((x) => x * 2); }

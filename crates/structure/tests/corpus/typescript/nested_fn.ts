// expect: total=6 functions=2 outer=4 o2=2
// rules: nesting nested_functions
function outer(a: boolean) {
  if (a) {                          // +1
    function inner(c: boolean) {    // sube el nivel
      if (c) { }                    // +1 +2
    }
  }
}

function o2() {
  function inner(c: boolean) {
    if (c) { }                      // +1 +1
  }
}

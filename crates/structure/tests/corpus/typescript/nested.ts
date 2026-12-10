// expect: total=9 functions=1 nested=9
// rules: structural nesting
function nested(c1: boolean, c2: boolean): void {
  if (c1) {                          // +1
    for (let i = 0; i < 10; i++) {   // +2 (nivel 1)
      while (c2) { }                 // +3 (nivel 2)
    }
  }
  try {
  } catch (e) {                      // +1
    if (c2) { }                      // +2 (nivel 1)
  }
}

// expect: total=5 functions=1 loops=5
// rules: structural fundamental nesting
function loops(xs) {
  a: for (let i = 0; i < 3; i++) {    // +1
    for (const x of xs) {             // +2
      break a;                        // +1
    }
  }
  try { } catch (e) { }               // +1
}

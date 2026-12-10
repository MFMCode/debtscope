// expect: total=2 functions=1 value=2
// rules: structural hybrid
fn value(c: bool) -> i32 {
    let x = if c { 1 } else { 2 };   // +1 (if) +1 (else)
    x
}

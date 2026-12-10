// expect: total=3 functions=1 pick=3
// rules: structural
fn pick(x: Option<i32>) -> i32 {
    let _plain = 1;                         // no suma
    let Some(v) = x else { return 0 };      // +1 (let … else)
    if let Some(_) = x { }                  // +1
    while let Some(_) = x { break; }        // +1
    v
}

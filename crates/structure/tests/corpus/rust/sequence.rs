// expect: total=4 functions=1 sequence=4
// rules: structural
fn sequence(a: bool, xs: &[i32]) {
    if a { }                    // +1
    for _x in xs { }            // +1
    while a { }                 // +1
    match a { _ => {} }         // +1
}

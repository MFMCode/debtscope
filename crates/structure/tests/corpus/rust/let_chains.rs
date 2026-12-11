// expect: total=11 functions=5 chain=2 with_bool=2 in_while=2 nested=4 plain=1
// rules: sequences nesting
// Las cadenas `let` (edición 2024) llevan `&&` fuera de un `binary_expression`.
fn chain(a: Option<u8>, b: Option<u8>) {
    if let Some(x) = a && let Some(y) = b && x > y { }          // +1 (if) +1 (&&)
}
fn with_bool(a: Option<u8>, c: bool) {
    if c && let Some(x) = a && x > 0 { }                        // +1 (if) +1 (&&)
}
fn in_while(a: Option<u8>) {
    while let Some(x) = a && x > 0 { }                          // +1 (while) +1 (&&)
}
fn nested(c: bool, a: Option<u8>) {
    if c {                                                      // +1
        if let Some(x) = a && x > 0 { }                         // +2 (if) +1 (&&)
    }
}
fn plain(a: Option<u8>) {
    if let Some(_) = a { }                                      // +1 (if)
}

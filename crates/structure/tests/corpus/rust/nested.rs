// expect: total=9 functions=1 nested=9
// rules: structural nesting
fn nested(c1: bool, c2: bool, r: Result<(), ()>) {
    if c1 {                          // +1
        for _ in 0..10 {             // +2 (nivel 1)
            while c2 { }             // +3 (nivel 2)
        }
    }
    match r {                        // +1
        Err(_) => { if c2 { } }      // +2 (nivel 1)
        _ => {}
    }
}

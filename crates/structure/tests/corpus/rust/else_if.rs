// expect: total=29 functions=8 chain=3 in_else=4 mixed=5 ladder=4 in_loop=4 mid=2 cond_else_if=3 if_in_condition=4
// rules: hybrid nesting
fn chain(a: bool, b: bool) {
    if a { } else if b { } else { }             // +1 +1 +1
}

fn in_else(a: bool, b: bool) {
    if a { } else { if b { } }                  // +1 +1 y el interior +1 +1
}

fn mixed(a: bool, b: bool, c: bool) {
    if a { } else if b { if c { } } else { }    // +1 +1, interior +2, else +1
}

fn ladder(a: bool, b: bool, c: bool) {
    if a { } else if b { } else if c { } else { }   // +1 +1 +1 +1
}

fn in_loop(xs: &[bool], a: bool) {
    for _x in xs {                              // +1
        if a { } else { }                       // +2 y else +1
    }
}

fn mid(a: bool, b: bool) {
    if a { } else if b { }                      // +1 +1
}

fn cond_else_if(a: bool, b: bool, c: bool) {
    if a { } else if b && c { }                 // +1 +1 y la secuencia +1
}

fn if_in_condition(a: bool) {
    if if a { true } else { false } { }         // +1, el interior +2 y su else +1
}

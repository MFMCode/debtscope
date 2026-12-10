// expect: total=8 functions=4 plain=2 in_if=4 pure=0 chained=2
// rules: nested_functions nesting no_count
fn plain(c: bool) { let _r = || { if c { } }; }              // cierre: nivel 1, if +2

fn in_if(c: bool) {
    if c {                                                    // +1
        let _r = || { if c { } };                             // if +3
    }
}

fn pure(xs: &[i32]) -> Vec<i32> { xs.iter().map(|x| x * 2).collect() }

fn chained(c: bool) {
    let _f = |x: bool| { if x { } };                          // +2
    let _g = |x: i32| x + 1;                                  // 0
    let _ = c;
}

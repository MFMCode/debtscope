// expect: total=6 functions=2 outer=4 o2=2
// rules: nesting nested_functions
fn outer(a: bool) {
    if a {                      // +1
        fn inner(c: bool) {     // sube el nivel
            if c { }            // +1 +2
        }
    }
}

fn o2() {
    fn inner(c: bool) {
        if c { }                // +1 +1
    }
}

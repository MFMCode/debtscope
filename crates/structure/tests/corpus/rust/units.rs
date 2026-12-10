// expect: total=6 functions=4 a=1 b=3 d=1 free=1
// rules: structural
struct S;

impl S {
    fn a(&self, c: bool) { if c { } }
    fn b(&self, c: bool) { if c { if c { } } }
}

trait T {
    fn d(c: bool) { while c { } }
}

fn free(c: bool) { if c { } }

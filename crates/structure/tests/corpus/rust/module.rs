// expect: total=2 functions=1 f=1 <module>=1
// rules: structural
const _: () = if true { };

fn f(c: bool) { if c { } }

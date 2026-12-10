// expect: total=20 functions=4 sum_of_primes=7 unlabeled=6 labeled_break=4 labeled_block=3
// rules: fundamental nesting
fn sum_of_primes(max: u32) -> u32 {
    let mut total = 0;
    'out: for i in 1..=max {         // +1
        for j in 2..i {              // +2
            if i % j == 0 {          // +3
                continue 'out;       // +1
            }
        }
        total += i;
    }
    total
}

fn unlabeled(max: u32) -> u32 {
    let mut total = 0;
    for i in 1..=max {               // +1
        for j in 2..i {              // +2
            if i % j == 0 {          // +3
                continue;            // no suma
            }
        }
        total += i;
    }
    total
}

fn labeled_break(xs: &[u32]) {
    'a: loop {                       // +1
        for _x in xs {               // +2
            break 'a;                // +1
        }
    }
}

fn labeled_block(c: bool) {
    'blk: {                          // un bloque con etiqueta no suma
        if c { break 'blk; }         // +1 (if) +1 (salto)
    }
    if c { }                         // +1
}

// expect: total=7 functions=1 shapes=7
// rules: structural hybrid fundamental no_count
fn shapes(x: Option<i32>, v: Vec<i32>) -> i32 {
    let Some(n) = x else { return 0 };          // +1
    loop { break; }                              // +1
    while let Some(_) = v.first() { break; }     // +1
    if let Some(m) = x { } else { }              // +1 (if) +1 (else)
    let r = match x {                            // +1
        Some(k) if k > 0 && k < 9 => 1,          //  +1 (&&; la guarda no suma)
        _ => 2,
    };
    println!("{}", if n > 0 { 1 } else { 2 });   // 0 (contenido de una macro)
    r
}

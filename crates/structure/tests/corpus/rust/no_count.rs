// expect: total=4 functions=2 quiet=4
// rules: no_count
async fn quiet(x: Option<i32>, r: Result<i32, ()>, n: i32) -> Result<i32, ()> {
    let v = r?;                       // `?` no suma
    let w = other().await;            // `.await` no suma
    let _ = (v, w);
    for i in 0..n {                   // +1
        if i == 1 { continue; }       // +2; `continue` sin etiqueta no suma
        break;                        // no suma
    }
    match x {                         // +1
        Some(_) => {}
        None => {}
    }
    unsafe { }                        // no suma
    return Ok(v);                     // no suma
}
async fn other() -> i32 { 1 }

// expect: total=26 functions=10 all_and=2 all_or=2 mixed_or=4 mixed_long=4 negated=3 grouped_same=2 grouped_other=3 cut_by_sum=3 outside=3
// rules: fundamental sequences
func all_and(_ a: Bool, _ b: Bool, _ c: Bool, _ d: Bool) { if a && b && c && d { } }
func all_or(_ a: Bool, _ b: Bool, _ c: Bool, _ d: Bool) { if a || b || c || d { } }
func mixed_or(_ a: Bool, _ b: Bool, _ c: Bool, _ d: Bool) { if a || b && c || d { } }
func mixed_long(_ a: Bool, _ b: Bool, _ c: Bool, _ d: Bool, _ e: Bool, _ f: Bool) {
    if a && b && c || d || e && f { }
}
func negated(_ a: Bool, _ b: Bool, _ c: Bool) { if a && !(b && c) { } }
func grouped_same(_ a: Bool, _ b: Bool, _ c: Bool) { if a && (b && c) { } }
func grouped_other(_ a: Bool, _ b: Bool, _ c: Bool) { if a && (b || c) { } }
// Una suma corta la secuencia: lo de dentro del paréntesis es otra.
func cut_by_sum(_ a: Int, _ b: Int, _ c: Int, _ d: Int) { if a > 0 && b + (c > 0 && d > 0) > 0 { } }
func outside(_ a: Bool, _ b: Bool) -> Bool {
    let x = a && b                      // +1
    call(a || b)                        // +1
    return x && b                       // +1
}
func call(_ v: Bool) { }

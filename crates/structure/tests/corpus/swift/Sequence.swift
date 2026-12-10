// expect: total=5 functions=1 sequence=5
// rules: structural
func sequence(_ a: Bool, _ xs: [Int]) {
    if a { }                            // +1
    for _ in xs { }                     // +1
    while a { }                         // +1
    repeat { } while a                  // +1
    switch xs.count {                   // +1
    case 1:
        break
    default:
        break
    }
}

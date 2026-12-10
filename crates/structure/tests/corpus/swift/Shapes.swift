// expect: total=7 functions=1 s=7
// rules: structural fundamental nesting no_count
func s(_ a: Int?, _ xs: [Int]) -> Int {
    let v = a ?? 0                          // 0
    guard v > 0 else { return 0 }           // +1
    outer: for x in xs {                    // +1
        if x > v { break outer }            // +2, +1
    }
    repeat { } while v > 1                  // +1
    switch v {                              // +1
    case 1: return 1
    default: return 2
    }
}

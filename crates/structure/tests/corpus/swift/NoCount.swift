// expect: total=3 functions=1 quiet=3
// rules: no_count
func quiet(_ n: Int, _ o: Int?, _ xs: [Int]) throws -> Int {
    let a = o ?? 0                          // no suma
    let b = try? compute()                  // no suma
    let c = o!                              // no suma
    let d = xs.first?.description           // no suma
    defer { cleanup() }                     // no suma
    do {                                    // no suma
        try work()
    }
    for i in 0..<n {                        // +1
        if i == 1 { continue }              // +2; `continue` sin etiqueta no suma
        break
    }
    return n
}

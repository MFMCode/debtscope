// expect: total=20 functions=4 sumOfPrimes=7 unlabeled=6 labeledBreak=4 labeledDo=3
// rules: fundamental nesting
func sumOfPrimes(_ max: Int) -> Int {
    var total = 0
    outer: for i in 1...max {               // +1
        for j in 2..<i {                    // +2
            if i % j == 0 {                 // +3
                continue outer              // +1
            }
        }
        total += i
    }
    return total
}

func unlabeled(_ max: Int) -> Int {
    var total = 0
    for i in 1...max {                      // +1
        for j in 2..<i {                    // +2
            if i % j == 0 {                 // +3
                continue                    // no suma
            }
        }
        total += i
    }
    return total
}

func labeledBreak(_ xs: [Int]) {
    a: while true {                         // +1
        for _ in xs {                       // +2
            break a                         // +1
        }
    }
}

func labeledDo(_ c: Bool) {
    blk: do {                               // un `do` con etiqueta no suma
        if c { break blk }                  // +1 (if) +1 (salto)
    }
    if c { }                                // +1
}

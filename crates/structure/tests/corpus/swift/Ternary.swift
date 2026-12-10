// expect: total=7 functions=3 plain=1 in_if=3 chained=3
// rules: structural nesting
func plain(_ a: Bool, _ b: Int, _ c: Int) -> Int {
    let x = a ? b : c                       // +1
    return x
}

func in_if(_ p: Bool, _ a: Bool, _ b: Int, _ c: Int) -> Int {
    if p {                                  // +1
        return a ? b : c                    // +1 +1
    }
    return 0
}

func chained(_ a: Bool, _ b: Int, _ c: Bool, _ d: Int, _ e: Int) -> Int {
    return a ? b : c ? d : e                // +1 y la segunda +1 +1
}

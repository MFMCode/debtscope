// expect: total=8 functions=4 plain=2 in_if=4 pure=0 local=2
// rules: nested_functions nesting no_count
func plain(_ c: Bool) {
    let r = { if c { } }                    // el cierre sube el nivel: if +2
}

func in_if(_ c: Bool) {
    if c {                                  // +1
        let r = { if c { } }                // if +3
    }
}

func pure(_ xs: [Int]) -> [Int] { return xs.map { $0 * 2 } }

func local(_ c: Bool) {
    func inner(_ x: Bool) {                 // una función local sube el nivel
        if x { }                            // +1 +1
    }
}

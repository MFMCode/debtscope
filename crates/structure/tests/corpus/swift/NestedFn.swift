// expect: total=6 functions=2 outer=4 o2=2
// rules: nesting nested_functions
func outer(_ a: Bool) {
    if a {                                      // +1
        func inner(_ c: Bool) {                 // sube el nivel
            if c { }                            // +1 +2
        }
    }
}

func o2() {
    func inner(_ c: Bool) {
        if c { }                                // +1 +1
    }
}

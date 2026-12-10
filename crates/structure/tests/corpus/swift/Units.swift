// expect: total=11 functions=8 x=2 y=2 z=2 m=1 free=1
// rules: structural nesting
class S {
    var x: Int {                                // una propiedad calculada es una unidad (getter y setter juntos)
        get {
            if a { return 1 }                   // +1
            return 2
        }
        set { if newValue > 0 { } }             // +1
    }
    var y: Int { if a { return 1 } else { return 2 } }      // forma abreviada: +1 (if) +1 (else)
    var z: Int = 0 {                            // observadores: una unidad
        willSet { if newValue > 0 { } }         // +1
        didSet { if oldValue > 0 { } }          // +1
    }
    init(a: Int) { if a > 0 { } }               // +1
    deinit { if a { } }                         // +1
    subscript(i: Int) -> Int {                  // +1
        if i > 0 { return 1 }
        return 0
    }
    func m(_ c: Bool) { if c { } }              // +1
}

func free(_ c: Bool) { if c { } }               // +1

// expect: total=29 functions=9 chain=3 in_else=4 mixed=5 ladder=4 in_loop=4 mid=2 cond_else_if=3 block_comment=2 line_comment=2
// rules: hybrid nesting
func chain(_ a: Bool, _ b: Bool) {
    if a { } else if b { } else { }                 // +1 +1 +1
}

func in_else(_ a: Bool, _ b: Bool) {
    if a { } else { if b { } }                      // +1 +1 y el interior +1 +1
}

func mixed(_ a: Bool, _ b: Bool, _ c: Bool) {
    if a { } else if b { if c { } } else { }        // +1 +1, interior +2, else +1
}

func ladder(_ a: Bool, _ b: Bool, _ c: Bool) {
    if a { } else if b { } else if c { } else { }   // +1 +1 +1 +1
}

func in_loop(_ xs: [Bool], _ a: Bool) {
    for _ in xs {                                   // +1
        if a { } else { }                           // +2 y else +1
    }
}

func mid(_ a: Bool, _ b: Bool) {
    if a { } else if b { }                          // +1 +1
}

func cond_else_if(_ a: Bool, _ b: Bool, _ c: Bool) {
    if a { } else if b && c { }                     // +1 +1 y la secuencia +1
}

// Un comentario entre `else` y `if` no convierte el `else if` en un `if` anidado.
func block_comment(_ a: Bool, _ b: Bool) {
    if a { } else /* nota */ if b { }               // +1 +1
}

func line_comment(_ a: Bool, _ b: Bool) {
    if a { } else // nota
        if b { }                                    // +1 +1
}

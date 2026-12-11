// expect: total=29 functions=9 chain=3 in_else=4 mixed=5 ladder=4 in_loop=4 mid=2 cond_else_if=3 block_comment=2 line_comment=2
// rules: hybrid nesting
class ElseIf {
    void chain(boolean a, boolean b) {
        if (a) { } else if (b) { } else { }              // +1 +1 +1
    }

    void in_else(boolean a, boolean b) {
        if (a) { } else { if (b) { } }                   // +1 +1 y el interior +1 +1
    }

    void mixed(boolean a, boolean b, boolean c) {
        if (a) { } else if (b) { if (c) { } } else { }   // +1 +1, interior +2, else +1
    }

    void ladder(boolean a, boolean b, boolean c) {
        if (a) { } else if (b) { } else if (c) { } else { }   // +1 +1 +1 +1
    }

    void in_loop(boolean[] xs, boolean a) {
        for (boolean x : xs) {                           // +1
            if (a) { } else { }                          // +2 y else +1
        }
    }

    void mid(boolean a, boolean b) {
        if (a) { } else if (b) { }                       // +1 +1
    }

    void cond_else_if(boolean a, boolean b, boolean c) {
        if (a) { } else if (b && c) { }                  // +1 +1 y la secuencia +1
    }

    // Un comentario entre `else` y `if` no convierte el `else if` en un `if` anidado.
    void block_comment(boolean a, boolean b) {
        if (a) { } else /* nota */ if (b) { }            // +1 +1
    }

    void line_comment(boolean a, boolean b) {
        if (a) { } else // nota
            if (b) { }                                   // +1 +1
    }
}

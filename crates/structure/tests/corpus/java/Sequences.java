// expect: total=26 functions=10 all_and=2 all_or=2 mixed_or=4 mixed_long=4 negated=3 grouped_same=2 grouped_other=3 cut_by_sum=3 outside=3
// rules: fundamental sequences
class Sequences {
    void all_and(boolean a, boolean b, boolean c, boolean d) { if (a && b && c && d) { } }
    void all_or(boolean a, boolean b, boolean c, boolean d) { if (a || b || c || d) { } }
    void mixed_or(boolean a, boolean b, boolean c, boolean d) { if (a || b && c || d) { } }
    void mixed_long(boolean a, boolean b, boolean c, boolean d, boolean e, boolean f) {
        if (a && b && c || d || e && f) { }
    }
    void negated(boolean a, boolean b, boolean c) { if (a && !(b && c)) { } }
    void grouped_same(boolean a, boolean b, boolean c) { if (a && (b && c)) { } }
    void grouped_other(boolean a, boolean b, boolean c) { if (a && (b || c)) { } }
    // Una suma corta la secuencia: lo de dentro del paréntesis es otra.
    void cut_by_sum(int a, int b, int c, int d) { if (a > 0 && b + (c > 0 && d > 0) > 0) { } }
    boolean outside(boolean a, boolean b) {
        boolean x = a && b;                              // +1
        call(a || b);                                    // +1
        return x && b;                                   // +1
    }
    void call(boolean v) { }
}

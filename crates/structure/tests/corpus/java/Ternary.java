// expect: total=7 functions=3 plain=1 in_if=3 chained=3
// rules: structural nesting
class Ternary {
    int plain(boolean a, int b, int c) {
        int x = a ? b : c;                               // +1
        return x;
    }

    int in_if(boolean p, boolean a, int b, int c) {
        if (p) {                                         // +1
            return a ? b : c;                            // +1 +1
        }
        return 0;
    }

    int chained(boolean a, int b, boolean c, int d, int e) {
        return a ? b : c ? d : e;                        // +1 y la segunda +1 +1
    }
}

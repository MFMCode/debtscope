// expect: total=5 functions=1 sequence=5
// rules: structural
class Sequence {
    void sequence(boolean a, int[] xs) {
        if (a) { }                                   // +1
        for (int x : xs) { }                         // +1
        while (a) { }                                // +1
        do { } while (a);                            // +1
        switch (xs.length) { case 1: break; default: break; }   // +1
    }
}

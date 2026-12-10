// expect: total=9 functions=1 nested=9
// rules: structural nesting
class Nested {
    void nested(boolean c1, boolean c2) {
        try {
            if (c1) {                                // +1
                for (int i = 0; i < 10; i++) {       // +2 (nivel 1)
                    while (c2) { }                   // +3 (nivel 2)
                }
            }
        } catch (IllegalStateException | IllegalArgumentException e) {   // +1
            if (c2) { }                              // +2 (nivel 1)
        }
    }
}

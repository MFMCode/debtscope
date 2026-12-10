// expect: total=6 functions=2 outer=4 o2=2
// rules: nesting nested_functions
class NestedFn {
    void outer(boolean a) {
        if (a) {                                         // +1
            class Local {
                void inner(boolean c) {                  // un método local sube el nivel
                    if (c) { }                           // +1 +2
                }
            }
        }
    }

    void o2() {
        class Local {
            void inner(boolean c) {
                if (c) { }                               // +1 +1
            }
        }
    }
}

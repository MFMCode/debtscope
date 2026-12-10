// expect: total=9 functions=6 S=1 a=1 b=3 f=1 m=1 d=1 <module>=1
// rules: structural nesting
class S {
    S(boolean c) { if (c) { } }                          // constructor: +1
    void a(boolean c) { if (c) { } }                     // +1
    void b(boolean c) { if (c) { if (c) { } } }          // +1 +2
    static Runnable f = () -> { if (true) { } };         // una lambda de campo es una unidad llamada f: +1
    static { if (Boolean.TRUE) { } }                     // un inicializador estático va a <module>: +1

    class Inner {
        void m(boolean c) { if (c) { } }                 // un método de clase interna es independiente: +1
    }

    interface I {
        default void d(boolean c) { if (c) { } }         // +1
    }
}

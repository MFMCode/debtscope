// expect: total=8 functions=4 plain=2 in_if=4 pure=0 anonymous=2
// rules: nested_functions nesting no_count
class Closures {
    void plain(boolean c) { Runnable r = () -> { if (c) { } }; }       // la lambda sube el nivel: if +2

    void in_if(boolean c) {
        if (c) {                                                       // +1
            Runnable r = () -> { if (c) { } };                         // if +3
        }
    }

    List<Integer> pure(List<Integer> xs) { return xs.stream().map(x -> x * 2).toList(); }

    void anonymous(boolean c) {
        Runnable r = new Runnable() {
            public void run() { if (c) { } }                           // el método de la clase anónima sube el nivel: +2
        };
    }
}

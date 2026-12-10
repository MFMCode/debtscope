// expect: total=2 functions=2 getWords=1 arrowSwitch=1
// rules: structural no_count
class Switch {
    String getWords(int n) {
        switch (n) {                                     // +1, una sola vez
            case 1: return "one";
            case 2: return "two";
            case 3: return "three";
            default: return "other";
        }
    }

    int arrowSwitch(int n) {
        return switch (n) {                              // +1 (expresión)
            case 1 -> 10;
            case 2 -> 20;
            default -> 0;
        };
    }
}

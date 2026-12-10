// expect: total=20 functions=4 sumOfPrimes=7 unlabeled=6 labeledBreak=4 labeledBlock=3
// rules: fundamental nesting
class Labels {
    int sumOfPrimes(int max) {
        int total = 0;
        OUT:
        for (int i = 1; i <= max; ++i) {                 // +1
            for (int j = 2; j < i; ++j) {                // +2
                if (i % j == 0) {                        // +3
                    continue OUT;                        // +1
                }
            }
            total += i;
        }
        return total;
    }

    int unlabeled(int max) {
        int total = 0;
        for (int i = 1; i <= max; ++i) {                 // +1
            for (int j = 2; j < i; ++j) {                // +2
                if (i % j == 0) {                        // +3
                    continue;                            // no suma
                }
            }
            total += i;
        }
        return total;
    }

    void labeledBreak(int[] xs) {
        a:
        while (true) {                                   // +1
            for (int x : xs) {                           // +2
                break a;                                 // +1
            }
        }
    }

    void labeledBlock(boolean c) {
        blk: {                                           // un bloque con etiqueta no suma
            if (c) { break blk; }                        // +1 (if) +1 (salto)
        }
        if (c) { }                                       // +1
    }
}

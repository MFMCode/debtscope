// expect: total=3 functions=1 quiet=3
// rules: no_count
class NoCount {
    void quiet(int n, List<Integer> xs) throws Exception {
        synchronized (this) { }                          // no suma
        try {                                            // no suma
            assert n > 0;                                // no suma
        } finally {                                      // no suma
        }
        for (int i = 0; i < n; i++) {                    // +1
            if (i == 1) { continue; }                    // +2; `continue` sin etiqueta no suma
            break;
        }
        return;
    }
}

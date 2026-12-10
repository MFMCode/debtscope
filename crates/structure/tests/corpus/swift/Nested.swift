// expect: total=9 functions=1 nested=9
// rules: structural nesting
func nested(_ c1: Bool, _ c2: Bool) {
    do {
        if c1 {                             // +1
            for _ in 0..<10 {               // +2 (nivel 1)
                while c2 { }                // +3 (nivel 2)
            }
        }
    } catch {                               // +1
        if c2 { }                           // +2 (nivel 1)
    }
}

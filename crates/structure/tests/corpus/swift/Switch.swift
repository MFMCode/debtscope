// expect: total=1 functions=1 getWords=1
// rules: structural no_count
func getWords(_ n: Int) -> String {
    switch n {                              // +1, una sola vez
    case 1: return "one"
    case 2: return "two"
    case 3: return "three"
    default: return "other"
    }
}

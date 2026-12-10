// expect: total=2 functions=2 getWords=1 noSubject=1
// rules: structural no_count
fun getWords(n: Int): String {
    return when (n) {                       // +1, una sola vez
        1 -> "one"
        2 -> "two"
        3 -> "three"
        else -> "other"
    }
}

fun noSubject(n: Int): String {
    return when {                           // +1
        n < 0 -> "negative"
        n == 0 -> "zero"
        else -> "positive"
    }
}

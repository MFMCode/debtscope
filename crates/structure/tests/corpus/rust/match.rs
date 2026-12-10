// expect: total=1 functions=1 get_words=1
// rules: structural no_count
fn get_words(n: u32) -> &'static str {
    match n {                        // +1, una sola vez
        1 => "one",
        2 => "two",
        3 => "three",
        _ => "other",
    }
}

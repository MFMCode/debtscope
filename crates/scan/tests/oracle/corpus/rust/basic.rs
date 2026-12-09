// Corpus: line comments, mixed lines, blocks, strings and raw strings.
use std::fmt;

/* block comment
   spanning lines */
fn main() {
    let a = 1; // trailing comment
    /* inline */ let b = 2;
    let s = "// not a comment";
    let t = "/* not a block";
    let u = 3;

    // marker in a comment: TODO
    println!("{a} {b} {s} {t} {u}");
}

/* outer /* nested */ still inside */
fn nested() {}

/* open

   blank line inside the block */
fn after_block() {}

fn raw_strings() {
    let raw = r#"/* raw string"#;
    let raw2 = r##"a "# b"##;
    let lifetime: &'static str = "x";
    let ch = 'x';
    let esc = '\'';
}

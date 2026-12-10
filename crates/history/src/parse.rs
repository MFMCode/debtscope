//! Analizador de la salida de `git log --numstat -z`.
//!
//! El formato lo fija el adaptador (`--format=%x1e%H%x1f%ct%x1f%aN%x1f%aE`): cada
//! commit es un *token* de cabecera seguido de un token por archivo (tres si es
//! un renombrado), y todos terminan en NUL. Un NUL no puede aparecer en una ruta,
//! por lo que dividir por NUL es inequívoco: una cabecera empieza por `0x1e` y un
//! archivo por `añadidas<TAB>borradas<TAB>`. Las rutas del renombrado se leen
//! por posición y nunca se confunden con una cabecera.

use std::io::BufRead;

use debtscope_core::{Author, Commit, FileChange, HistoryError};

const RECORD_START: u8 = 0x1e;
const FIELD_SEPARATOR: char = '\u{1f}';

/// Commit en construcción.
struct Builder {
    commit: Commit,
    max_files: usize,
}

impl Builder {
    fn push(&mut self, change: FileChange) {
        self.commit.files_changed += 1;
        if self.commit.files_changed > self.max_files {
            self.commit.changes.clear();
        } else {
            self.commit.changes.push(change);
        }
    }
}

fn malformed(detail: &str) -> HistoryError {
    HistoryError::Unusable(format!("unexpected output from git log: {detail}"))
}

/// Interpreta la salida completa de `git log`. Un commit con más de `max_files`
/// archivos conserva su recuento pero no su lista.
pub fn parse_log(mut reader: impl BufRead, max_files: usize) -> Result<Vec<Commit>, HistoryError> {
    let mut commits = Vec::new();
    let mut current: Option<Builder> = None;
    let mut token = Vec::new();
    let mut after_header = false;

    while let Some(mut bytes) = next_token(&mut reader, &mut token)? {
        if after_header && bytes.first() == Some(&b'\n') {
            bytes = &bytes[1..];
        }
        after_header = false;
        if bytes.is_empty() {
            continue;
        }

        if bytes[0] == RECORD_START {
            commits.extend(current.take().map(|builder| builder.commit));
            current = Some(Builder {
                commit: parse_header(&bytes[1..])?,
                max_files,
            });
            after_header = true;
            continue;
        }

        let builder = current
            .as_mut()
            .ok_or_else(|| malformed("file entry before any commit"))?;
        let (added, deleted, path) = split_stat(bytes)?;
        let change = if path.is_empty() {
            let previous = next_owned(&mut reader)?;
            let path = next_owned(&mut reader)?;
            FileChange {
                path: lossy(&path),
                previous_path: Some(lossy(&previous)),
                added,
                deleted,
            }
        } else {
            FileChange {
                path: lossy(path),
                previous_path: None,
                added,
                deleted,
            }
        };
        builder.push(change);
    }
    commits.extend(current.map(|builder| builder.commit));
    Ok(commits)
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Siguiente token sin su terminador, o `None` al final de la entrada.
fn next_token<'a>(
    reader: &mut impl BufRead,
    buffer: &'a mut Vec<u8>,
) -> Result<Option<&'a [u8]>, HistoryError> {
    buffer.clear();
    let read = reader
        .read_until(0, buffer)
        .map_err(|error| HistoryError::Unusable(error.to_string()))?;
    if read == 0 {
        return Ok(None);
    }
    if buffer.last() == Some(&0) {
        buffer.pop();
    }
    Ok(Some(buffer.as_slice()))
}

fn next_owned(reader: &mut impl BufRead) -> Result<Vec<u8>, HistoryError> {
    let mut buffer = Vec::new();
    next_token(reader, &mut buffer)?
        .map(<[u8]>::to_vec)
        .ok_or_else(|| malformed("truncated rename entry"))
}

fn parse_header(bytes: &[u8]) -> Result<Commit, HistoryError> {
    let text = String::from_utf8_lossy(bytes);
    let mut parts = text.splitn(3, FIELD_SEPARATOR);
    let (Some(id), Some(time), Some(rest)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(malformed("incomplete commit header"));
    };
    let (name, email) = rest
        .rsplit_once(FIELD_SEPARATOR)
        .ok_or_else(|| malformed("commit header without author email"))?;
    let time = time
        .parse::<i64>()
        .map_err(|_| malformed("commit time is not a number"))?;
    Ok(Commit {
        id: id.to_string(),
        time,
        author: Author {
            name: name.to_string(),
            email: email.to_string(),
        },
        files_changed: 0,
        changes: Vec::new(),
    })
}

/// Separa `añadidas<TAB>borradas<TAB>ruta`; `-` (binario) cuenta como 0.
fn split_stat(bytes: &[u8]) -> Result<(u64, u64, &[u8]), HistoryError> {
    let mut fields = bytes.splitn(3, |byte| *byte == b'\t');
    let (Some(added), Some(deleted), Some(path)) = (fields.next(), fields.next(), fields.next())
    else {
        return Err(malformed("file entry without line counts"));
    };
    Ok((count(added)?, count(deleted)?, path))
}

fn count(field: &[u8]) -> Result<u64, HistoryError> {
    if field == b"-" {
        return Ok(0);
    }
    std::str::from_utf8(field)
        .ok()
        .and_then(|text| text.parse().ok())
        .ok_or_else(|| malformed("line count is not a number"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &[u8], max_files: usize) -> Result<Vec<Commit>, HistoryError> {
        parse_log(text, max_files)
    }

    fn header(id: &str, time: i64, name: &str, email: &str) -> String {
        format!("\u{1e}{id}\u{1f}{time}\u{1f}{name}\u{1f}{email}\0")
    }

    fn change(path: &str, added: u64, deleted: u64) -> FileChange {
        FileChange {
            path: path.to_string(),
            previous_path: None,
            added,
            deleted,
        }
    }

    #[test]
    fn req_06_a_commit_with_files_is_parsed_with_author_time_and_counts() {
        let text = format!(
            "{}\n1\t0\ta.rs\03\t2\tsrc/b.rs\0",
            header("abc", 100, "Ana", "ana@x")
        );
        let commits = parse(text.as_bytes(), 50).unwrap();
        assert_eq!(
            commits,
            [Commit {
                id: "abc".to_string(),
                time: 100,
                author: Author {
                    name: "Ana".to_string(),
                    email: "ana@x".to_string()
                },
                files_changed: 2,
                changes: vec![change("a.rs", 1, 0), change("src/b.rs", 3, 2)],
            }]
        );
    }

    #[test]
    fn req_06_commits_keep_the_order_of_the_output_and_empty_output_has_none() {
        let text = format!(
            "{}\n1\t0\ta.rs\0{}\n2\t0\tb.rs\0",
            header("new", 200, "Ana", "a@x"),
            header("old", 100, "Luis", "l@x")
        );
        let ids: Vec<String> = parse(text.as_bytes(), 50)
            .unwrap()
            .into_iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, ["new", "old"]);
        assert_eq!(parse(b"", 50).unwrap(), []);
    }

    #[test]
    fn req_06_a_rename_carries_the_previous_path() {
        let text = format!(
            "{}\n1\t0\t\0old name.rs\0dir/new.rs\0",
            header("r", 1, "A", "a@x")
        );
        let commits = parse(text.as_bytes(), 50).unwrap();
        assert_eq!(
            commits[0].changes,
            [FileChange {
                path: "dir/new.rs".to_string(),
                previous_path: Some("old name.rs".to_string()),
                added: 1,
                deleted: 0
            }]
        );
        assert_eq!(commits[0].files_changed, 1);
    }

    #[test]
    fn req_06_a_path_that_looks_like_a_header_inside_a_rename_is_not_taken_for_one() {
        let text = format!(
            "{}\n0\t0\t\0\u{1e}old\0\u{1e}new\0{}\n4\t0\tz.rs\0",
            header("r", 2, "A", "a@x"),
            header("s", 1, "B", "b@x")
        );
        let commits = parse(text.as_bytes(), 50).unwrap();
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].changes[0].path, "\u{1e}new");
        assert_eq!(
            commits[0].changes[0].previous_path.as_deref(),
            Some("\u{1e}old")
        );
        assert_eq!(commits[1].changes, [change("z.rs", 4, 0)]);
    }

    #[test]
    fn req_06_binary_files_count_with_zero_lines() {
        let text = format!("{}\n-\t-\tlogo.png\0", header("b", 1, "A", "a@x"));
        let commits = parse(text.as_bytes(), 50).unwrap();
        assert_eq!(commits[0].changes, [change("logo.png", 0, 0)]);
    }

    #[test]
    fn req_07_a_commit_over_the_limit_keeps_its_count_but_not_its_files() {
        let entries: String = (0..5).map(|i| format!("1\t0\tf{i}.rs\0")).collect();
        let text = format!(
            "{}\n{entries}{}\n1\t0\tz.rs\0",
            header("big", 2, "A", "a@x"),
            header("s", 1, "A", "a@x")
        );
        let commits = parse(text.as_bytes(), 4).unwrap();
        assert_eq!((commits[0].files_changed, commits[0].changes.len()), (5, 0));
        assert_eq!((commits[1].files_changed, commits[1].changes.len()), (1, 1));

        let at_limit = parse(text.as_bytes(), 5).unwrap();
        assert_eq!(
            (at_limit[0].files_changed, at_limit[0].changes.len()),
            (5, 5)
        );
    }

    #[test]
    fn req_06_a_renamed_file_in_a_mass_commit_is_counted_once() {
        let text = format!("{}\n1\t0\t\0a\0b\0", header("m", 1, "A", "a@x"));
        let commits = parse(text.as_bytes(), 0).unwrap();
        assert_eq!((commits[0].files_changed, commits[0].changes.len()), (1, 0));
    }

    #[test]
    fn req_06_unusual_paths_and_names_are_kept_as_data() {
        let path = "we ird\t\"q\"\nname.rs";
        let text = format!(
            "{}\n1\t0\t{path}\0",
            header("x", 1, "Ana \"the\" <dev>", "ana@x")
        );
        let commits = parse(text.as_bytes(), 50).unwrap();
        assert_eq!(commits[0].changes[0].path, path);
        assert_eq!(commits[0].author.name, "Ana \"the\" <dev>");
    }

    #[test]
    fn req_06_a_separator_inside_the_name_does_not_break_the_header() {
        let text = format!("{}\n1\t0\ta.rs\0", header("x", 1, "A\u{1f}B", "a@x"));
        let commits = parse(text.as_bytes(), 50).unwrap();
        assert_eq!(commits[0].author.name, "A\u{1f}B");
        assert_eq!(commits[0].author.email, "a@x");
    }

    #[test]
    fn req_06_paths_that_are_not_utf8_are_converted_with_loss() {
        let mut bytes = header("x", 1, "A", "a@x").into_bytes();
        bytes.extend_from_slice(b"\n1\t0\tbad\xff.rs\0");
        let commits = parse(&bytes, 50).unwrap();
        assert_eq!(commits[0].changes[0].path, "bad\u{fffd}.rs");
    }

    #[test]
    fn req_06_a_commit_without_files_is_kept_and_blank_tokens_are_ignored() {
        let text = format!(
            "{}\n{}\n1\t0\ta.rs\0\0",
            header("empty", 2, "A", "a@x"),
            header("n", 1, "A", "a@x")
        );
        let commits = parse(text.as_bytes(), 50).unwrap();
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].files_changed, 0);
        assert_eq!(commits[1].files_changed, 1);
    }

    #[test]
    fn req_06_the_newline_after_a_header_is_optional_and_only_skipped_there() {
        let without = format!("{}1\t0\ta.rs\0", header("x", 1, "A", "a@x"));
        assert_eq!(
            parse(without.as_bytes(), 50).unwrap()[0].changes,
            [change("a.rs", 1, 0)]
        );

        let stray = format!("{}\n1\t0\ta.rs\0\n2\t0\tb.rs\0", header("x", 1, "A", "a@x"));
        assert!(matches!(
            parse(stray.as_bytes(), 50),
            Err(HistoryError::Unusable(_))
        ));
    }

    #[test]
    fn req_06_the_last_token_may_lack_its_terminator() {
        let text = format!("{}\n1\t0\ta.rs", header("x", 1, "A", "a@x"));
        assert_eq!(
            parse(text.as_bytes(), 50).unwrap()[0].changes,
            [change("a.rs", 1, 0)]
        );
    }

    proptest::proptest! {
        /// La salida lleva nombres y rutas de un repositorio no confiable: cualquier
        /// secuencia de bytes debe terminar con un resultado, nunca con un pánico.
        #[test]
        fn rnf_04_arbitrary_bytes_never_panic_and_respect_the_file_limit(
            bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..400),
            limit in 0usize..5,
        ) {
            if let Ok(commits) = parse(&bytes, limit) {
                for commit in commits {
                    proptest::prop_assert!(commit.changes.len() <= limit.min(commit.files_changed));
                    proptest::prop_assert!(commit.changes.is_empty() || commit.changes.len() == commit.files_changed);
                }
            }
        }

        #[test]
        fn rnf_04_structured_but_hostile_tokens_never_panic(
            tokens in proptest::collection::vec(
                proptest::prop_oneof![
                    proptest::strategy::Just("\u{1e}abc\u{1f}10\u{1f}A\u{1f}a@x".to_string()),
                    proptest::strategy::Just("\n1\t0\t".to_string()),
                    "[\u{1e}\u{1f}\\t\\n0-9a-z/-]{0,12}",
                ],
                0..12,
            ),
        ) {
            let text: String = tokens.iter().map(|t| format!("{t}\0")).collect();
            let _ = parse(text.as_bytes(), 3);
        }
    }

    #[test]
    fn req_06_malformed_output_is_an_unusable_history_and_never_a_panic() {
        let malformed_inputs: [&[u8]; 7] = [
            b"1\t0\ta.rs\0",
            b"\x1eabc\x1f10\0",
            b"\x1eabc\x1fnot-a-time\x1fA\x1fa@x\0",
            b"\x1eabc\x1f10\x1fA\x1fa@x\0\nx\ty\tz.rs\0",
            b"\x1eabc\x1f10\x1fA\x1fa@x\0\n1\ta.rs\0",
            b"\x1eabc\x1f10\x1fA\x1fa@x\0\n1\t0\t\0only-one\0",
            b"\x1eabc\x1f10A\x1fa@x\0",
        ];
        for input in malformed_inputs {
            assert!(
                matches!(parse(input, 50), Err(HistoryError::Unusable(_))),
                "{:?}",
                String::from_utf8_lossy(input)
            );
        }
    }
}

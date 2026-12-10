// expect: total=74 functions=3 find_provider=19 publish_entry=35 translate_mask=20
// rules: structural hybrid fundamental nesting sequences
// Reescritura propia de tres ejemplos publicados por SonarSource (apéndice C): misma
// estructura de control, otro dominio y otro código.

fn find_provider(catalog: &Catalog, request: &Request) -> Option<Provider> {
    if request.is_empty() {                                      // +1
        return Some(Provider::fallback());
    }
    let mut doubtful = false;
    for candidate in catalog.candidates(request.name()) {        // +1
        if candidate.is_enabled() && !candidate.is_private() {   // +2, y la secuencia +1
            if candidate.supports(request) {                     // +3
                let verdict = candidate.probe(request);
                if verdict.is_none() {                           // +4
                    if !doubtful {                               // +5
                        doubtful = true;
                    }
                } else if verdict == Some(true) {                // +1
                    return Some(candidate.provider());
                }
            }
        }
    }
    if doubtful {                                                // +1
        return Some(Provider::fallback());
    }
    None
}

// `synchronized` no tiene coste; el `catch` se escribe como `if let Err(..)`, que suma igual,
// y `while (true)` como `loop`.
fn publish_entry(entry: Entry, txn: &Txn) -> Result<(), Failure> {
    let index = shared.index();
    loop {                                                       // +1
        let outcome = index.reserve(&entry);
        {
            if head.is_some() {                                  // +2
                if head.version() > entry.version() {            // +3
                    return Err(Failure::Rollback);
                }
                if txn.is_active() {                             // +3
                    for e in chain(&head) {                      // +4
                        let version = e.version();
                        let depends = index.dependency(version, txn.status(), 0);
                        if depends == TIMED_OUT {                // +5
                            return Err(Failure::Retry(version));
                        }
                        if depends != 0 && depends != ABORTED {  // +5, y la secuencia +1
                            return Err(Failure::Rollback);
                        }
                    }
                }
            }
            entry.set_previous(head);
            head = entry;
            break;
        }
        if let Err(Failure::Retry(handle)) = outcome {           // +2
            let waited = index.wait(handle, txn.status(), MAX_WAIT);
            if waited != 0 && waited != ABORTED {                // +3, y la secuencia +1
                return Err(Failure::Rollback);
            }
            if let Err(Failure::Interrupted(cause)) = index.poll() {   // +3
                return Err(Failure::Wrapped(cause));
            }
        }
        if let Err(Failure::Interrupted(cause)) = outcome {      // +2
            return Err(Failure::Wrapped(cause));
        }
    }
    Ok(())
}

// El operador ternario de la versión original se escribe como `match`, que suma igual.
fn translate_mask(mask: &str, sep: &str) -> String {
    let mut out = String::with_capacity(mask.len());
    out.push('<');
    let mut i = match mask.starts_with('~') || mask.starts_with('^') {   // +1 (`||`), +1 (`match`)
        true => 1,
        false => 0,
    };
    let bytes = mask.as_bytes();
    while i < bytes.len() {                                      // +1
        let ch = bytes[i] as char;
        if RESERVED.contains(ch) {                               // +2
            out.push('%');
            out.push(ch);
        } else if ch == '#' {                                    // +1
            if i + 1 < bytes.len() && bytes[i + 1] == b'#' {     // +3, y la secuencia +1
                if i + 2 < bytes.len() && is_divider(bytes[i + 2] as char) {   // +4, y la secuencia +1
                    out.push_str("<deep:");
                    out.push_str(sep);
                    out.push_str(">");
                    i += 2;
                } else {                                         // +1
                    out.push_str("<rest>");
                    i += 1;
                }
            } else {                                             // +1
                out.push_str("<one:");
                out.push_str(sep);
                out.push_str(">");
            }
        } else if ch == '@' {                                    // +1
            out.push_str("<any>");
        } else if is_divider(ch) {                               // +1
            out.push_str(sep);
        } else {                                                 // +1
            out.push(ch);
        }
        i += 1;
    }
    out.push('>');
    out
}

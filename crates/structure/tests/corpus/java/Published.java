// expect: total=74 functions=3 findProvider=19 publishEntry=35 translateMask=20
// rules: structural hybrid fundamental nesting sequences
// Reescritura propia de tres ejemplos publicados por SonarSource (apéndice C): misma
// estructura de control, otro dominio y otro código.
class Published {
    Provider findProvider(Catalog catalog, Request request) {
        if (request.isEmpty()) {                                      // +1
            return FALLBACK;
        }
        boolean doubtful = false;
        for (Candidate candidate : catalog.candidates(request.name())) {   // +1
            if (candidate.enabled() && !candidate.isPrivate()) {      // +2, y la secuencia +1
                if (candidate.supports(request)) {                    // +3
                    Boolean verdict = candidate.probe(request);
                    if (verdict == null) {                            // +4
                        if (!doubtful) {                              // +5
                            doubtful = true;
                        }
                    } else if (verdict) {                             // +1
                        return candidate.provider();
                    }
                }
            }
        }
        if (doubtful) {                                               // +1
            return FALLBACK;
        }
        return null;
    }

    void publishEntry(Entry entry, Txn txn) throws Failure {
        Index index = shared.index();
        while (true) {                                                // +1
            try {
                synchronized (this) {
                    if (head != null) {                               // +2
                        if (head.version() > entry.version()) {       // +3
                            throw new Rollback();
                        }
                        if (txn.isActive()) {                         // +3
                            for (Entry e = head; e != null; e = e.previous()) {   // +4
                                long version = e.version();
                                long depends = index.dependency(version, txn.status(), 0);
                                if (depends == TIMED_OUT) {           // +5
                                    throw new Retry(version);
                                }
                                if (depends != 0 && depends != ABORTED) {   // +5, y la secuencia +1
                                    throw new Rollback();
                                }
                            }
                        }
                    }
                    entry.setPrevious(head);
                    head = entry;
                    break;
                }
            } catch (Retry err) {                                     // +2
                try {
                    long waited = index.await(err.version(), txn.status(), MAX_WAIT);
                    if (waited != 0 && waited != ABORTED) {           // +3, y la secuencia +1
                        throw new Rollback();
                    }
                } catch (InterruptedException cause) {                // +3
                    throw new Wrapped(cause);
                }
            } catch (InterruptedException cause) {                    // +2
                throw new Wrapped(cause);
            }
        }
    }

    String translateMask(String mask, String sep) {
        StringBuilder out = new StringBuilder("<");
        int i = mask.startsWith("~") || mask.startsWith("^") ? 1 : 0;   // +1 (`||`), +1 (ternario)
        while (i < mask.length()) {                                   // +1
            char ch = mask.charAt(i);
            if (RESERVED.indexOf(ch) != -1) {                         // +2
                out.append('%').append(ch);
            } else if (ch == '#') {                                   // +1
                if (i + 1 < mask.length() && mask.charAt(i + 1) == '#') {   // +3, y la secuencia +1
                    if (i + 2 < mask.length() && isDivider(mask.charAt(i + 2))) {   // +4, y la secuencia +1
                        out.append("<deep:").append(sep).append(">");
                        i += 2;
                    } else {                                          // +1
                        out.append("<rest>");
                        i += 1;
                    }
                } else {                                              // +1
                    out.append("<one:").append(sep).append(">");
                }
            } else if (ch == '@') {                                   // +1
                out.append("<any>");
            } else if (isDivider(ch)) {                               // +1
                out.append(sep);
            } else {                                                  // +1
                out.append(ch);
            }
            i += 1;
        }
        out.append('>');
        return out.toString();
    }
}

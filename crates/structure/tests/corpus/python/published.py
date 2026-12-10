# expect: total=74 functions=3 find_provider=19 publish_entry=35 translate_mask=20
# rules: structural hybrid fundamental nesting sequences
# Reescritura propia de tres ejemplos publicados por SonarSource (apéndice C): misma
# estructura de control, otro dominio y otro código.

def find_provider(catalog, request):
    if request.is_empty():                              # +1
        return FALLBACK
    doubtful = False
    for candidate in catalog.candidates(request.name):  # +1
        if candidate.enabled and not candidate.private: # +2, y la secuencia +1
            if candidate.supports(request):             # +3
                verdict = candidate.probe(request)
                if verdict is None:                     # +4
                    if not doubtful:                    # +5
                        doubtful = True
                elif verdict:                           # +1
                    return candidate.provider
    if doubtful:                                        # +1
        return FALLBACK
    return None


# `with lock` equivale a `synchronized` y no suma; `try` tampoco.
def publish_entry(entry, txn):
    global head
    index = shared.index
    while True:                                                   # +1
        try:
            with lock:
                if head is not None:                              # +2
                    if head.version > entry.version:              # +3
                        raise Rollback()
                    if txn.active:                                # +3
                        for e in chain(head):                     # +4
                            version = e.version
                            depends = index.dependency(version, txn.status, 0)
                            if depends == TIMED_OUT:              # +5
                                raise Retry(version)
                            if depends != 0 and depends != ABORTED:   # +5, y la secuencia +1
                                raise Rollback()
                entry.previous = head
                head = entry
                break
        except Retry as err:                                      # +2
            try:
                waited = index.wait(err.version, txn.status, MAX_WAIT)
                if waited != 0 and waited != ABORTED:             # +3, y la secuencia +1
                    raise Rollback()
            except Interrupted as cause:                          # +3
                raise Wrapped(cause)
        except Interrupted as cause:                              # +2
            raise Wrapped(cause)


def translate_mask(mask, sep):
    out = ["<"]
    i = 1 if mask.startswith("~") or mask.startswith("^") else 0   # +1 (`or`), +1 (condicional)
    while i < len(mask):                                # +1
        ch = mask[i]
        if ch in RESERVED:                              # +2
            out.append("%" + ch)
        elif ch == "#":                                 # +1
            if i + 1 < len(mask) and mask[i + 1] == "#":            # +3, y la secuencia +1
                if i + 2 < len(mask) and is_divider(mask[i + 2]):   # +4, y la secuencia +1
                    out.append("<deep:" + sep + ">")
                    i += 2
                else:                                   # +1
                    out.append("<rest>")
                    i += 1
            else:                                       # +1
                out.append("<one:" + sep + ">")
        elif ch == "@":                                 # +1
            out.append("<any>")
        elif is_divider(ch):                            # +1
            out.append(sep)
        else:                                           # +1
            out.append(ch)
        i += 1
    out.append(">")
    return "".join(out)

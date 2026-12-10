// expect: total=94 functions=4 findProvider=19 publishEntry=35 translateMask=20 persist=20
// rules: structural hybrid fundamental nesting sequences nested_functions
// Reescritura propia de cuatro ejemplos publicados por SonarSource (apéndice C): misma
// estructura de control, otro dominio y otro código.

function findProvider(catalog: Catalog, request: Request): Provider | null {
  if (request.isEmpty()) {                                       // +1
    return FALLBACK;
  }
  let doubtful = false;
  for (const candidate of catalog.candidates(request.name)) {    // +1
    if (candidate.enabled && !candidate.private) {               // +2, y la secuencia +1
      if (candidate.supports(request)) {                         // +3
        const verdict = candidate.probe(request);
        if (verdict === null) {                                  // +4
          if (!doubtful) {                                       // +5
            doubtful = true;
          }
        } else if (verdict) {                                    // +1
          return candidate.provider;
        }
      }
    }
  }
  if (doubtful) {                                                // +1
    return FALLBACK;
  }
  return null;
}

// Una sección crítica no suma. TypeScript solo admite un `catch` por `try`: los dos del
// original son aquí dos `try` seguidos en el mismo nivel, que suman igual.
function publishEntry(entry: Entry, txn: Txn): void {
  const index = shared.index();
  while (true) {                                                 // +1
    try {
      {
        if (head !== null) {                                     // +2
          if (head.version > entry.version) {                    // +3
            throw new Rollback();
          }
          if (txn.active()) {                                    // +3
            for (let e = head; e !== null; e = e.previous) {     // +4
              const version = e.version;
              const depends = index.dependency(version, txn.status(), 0);
              if (depends === TIMED_OUT) {                       // +5
                throw new Retry(version);
              }
              if (depends !== 0 && depends !== ABORTED) {        // +5, y la secuencia +1
                throw new Rollback();
              }
            }
          }
        }
        entry.previous = head;
        head = entry;
        break;
      }
    } catch (err) {                                              // +2
      try {
        const waited = index.wait(err.version, txn.status(), MAX_WAIT);
        if (waited !== 0 && waited !== ABORTED) {                // +3, y la secuencia +1
          throw new Rollback();
        }
      } catch (cause) {                                          // +3
        throw new Wrapped(cause);
      }
    }
    try {
      index.poll();
    } catch (cause) {                                            // +2
      throw new Wrapped(cause);
    }
  }
}

function translateMask(mask: string, sep: string): string {
  const out: string[] = ["<"];
  let i = mask.startsWith("~") || mask.startsWith("^") ? 1 : 0;  // +1 (`||`), +1 (ternario)
  while (i < mask.length) {                                      // +1
    const ch = mask.charAt(i);
    if (RESERVED.indexOf(ch) !== -1) {                           // +2
      out.push("%" + ch);
    } else if (ch === "#") {                                     // +1
      if (i + 1 < mask.length && mask.charAt(i + 1) === "#") {   // +3, y la secuencia +1
        if (i + 2 < mask.length && isDivider(mask.charAt(i + 2))) {   // +4, y la secuencia +1
          out.push("<deep:" + sep + ">");
          i += 2;
        } else {                                                 // +1
          out.push("<rest>");
          i += 1;
        }
      } else {                                                   // +1
        out.push("<one:" + sep + ">");
      }
    } else if (ch === "@") {                                     // +1
      out.push("<any>");
    } else if (isDivider(ch)) {                                  // +1
      out.push(sep);
    } else {                                                     // +1
      out.push(ch);
    }
    i += 1;
  }
  out.push(">");
  return out.join("");
}

function persist(model: Model, options: any, callback: any): Model {
  const self = model;
  if (typeof options === "function") {                           // +1
    callback = options;
    options = {};
  }
  options || (options = {});                                     // +1
  self.validate(self.snapshot(), function (err: Error | null) {
    if (err) {                                                   // +2
      callback && callback(err);                                 // +1
      return;
    }
    self.store(self.isFresh() ? "insert" : "update",             // +2
      options, function (err: Error | null, response: any) {
        const report: any = { options: options, response: response };
        if (err) {                                               // +3
          report.error = err;
          self.emit(FAILED, report);
        } else {                                                 // +1
          if (!self.announced) {                                 // +4
            self.announced = self.declare(SAVED);
          }
          if (response) {                                        // +4
            report.parsed = self.parse(response);
          }
          self.emit(SAVED, report);
        }
        callback && callback.apply(null, arguments);             // +1
      });
  });
  return self;
}

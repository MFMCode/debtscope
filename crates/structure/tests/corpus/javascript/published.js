// expect: total=20 functions=1 persist=20
// rules: structural hybrid fundamental nesting sequences nested_functions
// Reescritura propia de un ejemplo publicado por SonarSource (apéndice C): misma
// estructura de control, otro dominio y otro código.
function persist(model, options, callback) {
  const self = model;
  if (typeof options === "function") {                           // +1
    callback = options;
    options = {};
  }
  options || (options = {});                                     // +1
  self.validate(self.snapshot(), function (err) {
    if (err) {                                                   // +2
      callback && callback(err);                                 // +1
      return;
    }
    self.store(self.isFresh() ? "insert" : "update",             // +2
      options, function (err, response) {
        const report = { options: options, response: response };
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

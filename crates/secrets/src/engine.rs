//! El motor: busca las reglas en un texto y devuelve hallazgos ya enmascarados.

use std::borrow::Cow;

use debtscope_core::{Confidence, Masked, SecretFinding};

use crate::entropy;
use crate::placeholder::is_placeholder;
use crate::rules::{PRIVATE_KEY_RULE, RULES, Rule, compiled, private_key_header};

/// Texto de una supresión en una línea.
const IGNORE_MARKER: &str = "debtscope:ignore";

/// Caracteres base64 que ha de tener, como mínimo, el cuerpo de una clave privada.
const MIN_KEY_BODY: usize = 40;

/// Lo que encuentra [`scan_text`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScanResult {
    /// Ordenados por línea y regla.
    pub findings: Vec<SecretFinding>,
    /// Hallazgos ocultados por un `debtscope:ignore` en su línea o en la anterior.
    pub suppressed: u64,
}

/// Inicio de cada línea del texto, para pasar de un desplazamiento a un número de línea.
struct Lines<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn new(text: &'a str) -> Self {
        let mut starts = vec![0];
        starts.extend(
            text.bytes()
                .enumerate()
                .filter(|(_, b)| *b == b'\n')
                .map(|(at, _)| at + 1),
        );
        Self { text, starts }
    }

    /// Número de línea (desde 1) del desplazamiento `at`.
    fn number(&self, at: usize) -> usize {
        self.starts.partition_point(|start| *start <= at)
    }

    /// El texto de la línea `number` (desde 1), sin el salto de línea.
    fn text(&self, number: usize) -> &'a str {
        let Some(start) = number.checked_sub(1).and_then(|i| self.starts.get(i)) else {
            return "";
        };
        let end = self.starts.get(number).copied().unwrap_or(self.text.len());
        self.text[*start..end].trim_end_matches(['\n', '\r'])
    }

    fn suppressed(&self, line: usize) -> bool {
        self.text(line).contains(IGNORE_MARKER)
            || line
                .checked_sub(1)
                .is_some_and(|previous| self.text(previous).contains(IGNORE_MARKER))
    }
}

/// Una clave privada encontrada: su línea de cabecera y hasta dónde llega el bloque.
struct KeyBlock {
    masked: Masked,
    first: usize,
    last: usize,
}

/// La regla de entropía.
const ENTROPY_RULE: &str = "entropy_secret";

/// Los hallazgos de entropía, en las líneas donde una regla de formato fijo no ha encontrado
/// ya la clave.
fn entropy_hits(
    text: &str,
    fixed: &[(usize, &'static str, Confidence, Masked)],
) -> Vec<(usize, &'static str, Confidence, Masked)> {
    let mut out = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        if fixed.iter().any(|(line, ..)| *line == number) {
            continue;
        }
        for (confidence, length) in entropy::scan_line(line) {
            out.push((
                number,
                ENTROPY_RULE,
                confidence,
                Masked::length_only(length),
            ));
        }
    }
    out
}

/// Una clave de formato fijo encontrada: dónde está y de qué regla.
struct Hit {
    start: usize,
    end: usize,
    rule: &'static Rule,
}

/// Las claves de formato fijo de `text`, por posición. Una que va pegada a letras, dígitos o
/// `_` por delante, o a un carácter de su clase por detrás, es parte de una palabra más
/// larga; un valor de relleno tampoco cuenta.
fn hits(text: &str) -> Vec<Hit> {
    let bytes = text.as_bytes();
    let mut hits = Vec::new();
    for (rule, regex) in RULES.iter().zip(compiled()) {
        for candidate in regex.find_iter(text) {
            let (start, end) = (candidate.start(), candidate.end());
            let before = start.checked_sub(1).map(|at| bytes[at]);
            let after = bytes.get(end).copied();
            let in_longer_word = before.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
                || after.is_some_and(rule.continues);
            if !in_longer_word && !is_placeholder(&candidate.as_str()[rule.prefix_len()..]) {
                hits.push(Hit { start, end, rule });
            }
        }
    }
    hits.sort_by_key(|hit| hit.start);
    hits
}

/// El valor enmascarado de una clave encontrada: su prefijo fijo y su longitud.
fn mask(rule: &Rule, found: &str) -> Option<Masked> {
    Masked::with_prefix(&found[..rule.prefix_len()], found.chars().count())
}

/// `text` con cada clave de formato fijo sustituida por su valor enmascarado: es la última
/// barrera antes de escribir una salida, para que una clave que aparezca en una ruta, en el
/// nombre de una dependencia, en un comentario o en un mensaje no salga entera.
pub fn redact(text: &str) -> Cow<'_, str> {
    let hits = hits(text);
    if hits.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for hit in hits {
        if hit.start < copied {
            continue;
        }
        let Some(masked) = mask(hit.rule, &text[hit.start..hit.end]) else {
            continue;
        };
        out.push_str(&text[copied..hit.start]);
        out.push_str(masked.as_str());
        copied = hit.end;
    }
    out.push_str(&text[copied..]);
    Cow::Owned(out)
}

/// Busca secretos en `text`, el contenido del archivo `path`.
///
/// El valor completo no sale de aquí: cada hallazgo lleva solo el prefijo fijo de su regla
/// y una longitud (véase [`Masked`]). Los valores de relleno no son hallazgos.
pub fn scan_text(path: &str, text: &str) -> ScanResult {
    let lines = Lines::new(text);
    let mut found_hits: Vec<(usize, &'static str, Confidence, Masked)> = Vec::new();

    for hit in hits(text) {
        let found = &text[hit.start..hit.end];
        let Some(masked) = mask(hit.rule, found) else {
            continue;
        };
        found_hits.push((
            lines.number(hit.start),
            hit.rule.id,
            hit.rule.confidence,
            masked,
        ));
    }

    found_hits.extend(entropy_hits(text, &found_hits));

    let blocks = key_blocks(text, &lines);
    // Un bloque de clave privada es un solo hallazgo: lo que parezca otra clave dentro de él
    // no cuenta.
    let mut found = found_hits;
    found.retain(|(line, ..)| !blocks.iter().any(|b| (b.first..=b.last).contains(line)));
    found.extend(blocks.into_iter().map(|block| {
        (
            block.first,
            PRIVATE_KEY_RULE,
            Confidence::High,
            block.masked,
        )
    }));

    let mut result = ScanResult::default();
    for (line, rule, confidence, masked) in found {
        if lines.suppressed(line) {
            result.suppressed += 1;
        } else {
            result.findings.push(SecretFinding {
                rule,
                confidence,
                path: path.to_string(),
                line: u32::try_from(line).unwrap_or(u32::MAX),
                masked,
            });
        }
    }
    result
        .findings
        .sort_by(|a, b| a.line.cmp(&b.line).then(a.rule.cmp(b.rule)));
    result
}

/// Las claves privadas: una cabecera y, en las líneas siguientes y antes de `END` o del
/// final, al menos [`MIN_KEY_BODY`] caracteres base64. Citar la cabecera no basta.
fn key_blocks(text: &str, lines: &Lines<'_>) -> Vec<KeyBlock> {
    let mut blocks: Vec<KeyBlock> = Vec::new();
    // Hasta qué línea se ha mirado ya. Una cabecera dentro de lo ya mirado comparte `END` con
    // la anterior y su cuerpo es parte del de ella, así que no puede dar otro hallazgo; y no
    // volver a recorrerlo evita un coste cuadrático con miles de cabeceras sin `END`.
    let mut looked_until = 0usize;
    for header in private_key_header().captures_iter(text) {
        let whole = header.get(0).expect("la captura 0 siempre existe");
        let first = lines.number(whole.start());
        if first <= looked_until {
            continue;
        }
        let mut body = 0usize;
        let mut last = first;
        let mut number = first + 1;
        while number <= lines.starts.len() {
            let line = lines.text(number);
            if line.contains("-----END") {
                break;
            }
            let trimmed = line.trim();
            if !trimmed.is_empty()
                && trimmed
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
            {
                body += trimmed.len();
            }
            last = number;
            number += 1;
        }
        // Un texto que acaba en salto de línea no tiene una última línea vacía.
        if lines.text(last).is_empty() && last > first && last == lines.starts.len() {
            last -= 1;
        }
        looked_until = last;
        if body < MIN_KEY_BODY {
            continue;
        }
        let kind = header.get(1).map_or("", |kind| kind.as_str().trim());
        if let Some(masked) = Masked::block(kind, last - first + 1) {
            blocks.push(KeyBlock {
                masked,
                first,
                last,
            });
        }
    }
    blocks
}

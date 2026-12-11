//! El motor: busca las reglas en un texto y devuelve hallazgos ya enmascarados.

use std::borrow::Cow;
use std::collections::HashSet;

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
    /// Líneas que llevan `debtscope:ignore`, calculadas una vez.
    ignored: HashSet<usize>,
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
        let mut lines = Self {
            text,
            starts,
            ignored: HashSet::new(),
        };
        lines.ignored = text
            .match_indices(IGNORE_MARKER)
            .map(|(at, _)| lines.number(at))
            .collect();
        lines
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
        self.ignored.contains(&line) || self.ignored.contains(&line.wrapping_sub(1))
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
    fixed: &HashSet<usize>,
) -> Vec<(usize, &'static str, Confidence, Masked)> {
    let mut out = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        if fixed.contains(&number) {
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

/// Como [`hits`], pero sin el límite de palabra: para ocultar, no para informar. Una clave
/// pegada a letras por delante o por detrás se oculta también, y la ocultación llega hasta
/// el final de la racha de caracteres de la clave, así que no deja un trozo suelto.
fn hits_to_hide(text: &str) -> Vec<Hit> {
    let bytes = text.as_bytes();
    let mut hits = Vec::new();
    for (rule, regex) in RULES.iter().zip(compiled()) {
        for candidate in regex.find_iter(text) {
            if is_placeholder(&candidate.as_str()[rule.prefix_len()..]) {
                continue;
            }
            let mut end = candidate.end();
            while bytes.get(end).copied().is_some_and(rule.continues) {
                end += 1;
            }
            hits.push(Hit {
                start: candidate.start(),
                end,
                rule,
            });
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
    let hits = hits_to_hide(text);
    if hits.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for hit in hits {
        if hit.start < copied {
            continue;
        }
        let found = &text[hit.start..hit.end];
        // Si el valor no se pudiera enmascarar con su prefijo, se oculta solo con la longitud.
        let masked =
            mask(hit.rule, found).unwrap_or_else(|| Masked::length_only(found.chars().count()));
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

    let fixed: HashSet<usize> = found_hits.iter().map(|(line, ..)| *line).collect();
    found_hits.extend(entropy_hits(text, &fixed));

    let blocks = key_blocks(text, &lines);
    // Un bloque de clave privada es un solo hallazgo: lo que parezca otra clave dentro de él
    // no cuenta.
    let mut found = found_hits;
    found.retain(|(line, ..)| !in_block(&blocks, *line));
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

/// Si `line` cae dentro de alguno de los bloques, ordenados y sin solaparse.
fn in_block(blocks: &[KeyBlock], line: usize) -> bool {
    let after = blocks.partition_point(|block| block.first <= line);
    after > 0 && blocks[after - 1].last >= line
}

/// Caracteres base64 de un trozo de texto: la suma de las rachas de al menos 20, que no
/// cuentan palabras sueltas ni comillas, comas, prefijos de comentario o `\n` literales
/// (una clave de una cuenta de servicio va en un JSON de una línea).
fn base64_chars(segment: &str) -> usize {
    segment
        .split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=')))
        .map(str::len)
        .filter(|length| *length >= 20)
        .sum()
}

/// Las claves privadas: una cabecera y, a continuación y antes de `END`, de la siguiente
/// cabecera o del final, al menos [`MIN_KEY_BODY`] caracteres base64. Citar la cabecera no
/// basta. Cada línea se mira como mucho una vez: un cuerpo se corta en la siguiente cabecera.
fn key_blocks(text: &str, lines: &Lines<'_>) -> Vec<KeyBlock> {
    let mut blocks: Vec<KeyBlock> = Vec::new();
    for header in private_key_header().captures_iter(text) {
        let whole = header.get(0).expect("la captura 0 siempre existe");
        let first = lines.number(whole.start());
        // El resto de la línea de la cabecera también puede llevar el cuerpo (un JSON de una
        // línea) y hasta el `END`.
        let line_start = lines.starts[first - 1];
        let rest = &lines.text(first)[whole.end() - line_start..];
        let mut body = base64_chars(rest.split("-----END").next().unwrap_or(rest));
        let mut last = first;
        if !rest.contains("-----END") {
            let mut number = first + 1;
            while number <= lines.starts.len() {
                let line = lines.text(number);
                if line.contains("-----END") || line.contains("-----BEGIN") {
                    break;
                }
                body += base64_chars(line);
                last = number;
                number += 1;
            }
            // Un texto que acaba en salto de línea no tiene una última línea vacía.
            if lines.text(last).is_empty() && last > first && last == lines.starts.len() {
                last -= 1;
            }
        }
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

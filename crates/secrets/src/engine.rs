//! El motor: busca las reglas en un texto y devuelve hallazgos ya enmascarados.

use debtscope_core::{Confidence, Masked, SecretFinding};

use crate::placeholder::is_placeholder;
use crate::rules::{PRIVATE_KEY_RULE, RULES, compiled, private_key_header};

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

/// Busca secretos en `text`, el contenido del archivo `path`.
///
/// El valor completo no sale de aquí: cada hallazgo lleva solo el prefijo fijo de su regla
/// y una longitud (véase [`Masked`]). Los valores de relleno no son hallazgos.
pub fn scan_text(path: &str, text: &str) -> ScanResult {
    let bytes = text.as_bytes();
    let lines = Lines::new(text);
    let mut found: Vec<(usize, &'static str, Confidence, Masked)> = Vec::new();

    for (rule, regex) in RULES.iter().zip(compiled()) {
        for candidate in regex.find_iter(text) {
            let (start, end) = (candidate.start(), candidate.end());
            let before = start.checked_sub(1).map(|at| bytes[at]);
            let after = bytes.get(end).copied();
            let in_longer_word = before.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
                || after.is_some_and(rule.continues);
            if in_longer_word || is_placeholder(&candidate.as_str()[rule.prefix_len()..]) {
                continue;
            }
            let Some(masked) = Masked::with_prefix(
                &candidate.as_str()[..rule.prefix_len()],
                candidate.as_str().chars().count(),
            ) else {
                continue;
            };
            found.push((lines.number(start), rule.id, rule.confidence, masked));
        }
    }

    let blocks = key_blocks(text, &lines);
    // Un bloque de clave privada es un solo hallazgo: lo que parezca otra clave dentro de él
    // no cuenta.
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

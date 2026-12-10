//! Percentiles, score y cuadrantes de los hotspots.
//!
//! Churn y complejidad se convierten a rango percentil para que sean
//! comparables; el score es su producto y el cuadrante explica el motivo.

use serde::Serialize;

use crate::churn::{round_significant, round6};

/// Umbral de «alto» en cada eje.
pub const DEFAULT_THRESHOLD: f64 = 0.9;

/// Complejidad de un archivo y su origen. Nunca es una cadena (REQ-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Complexity {
    /// Complejidad cognitiva obtenida con una gramática.
    Structural(u64),
    /// Estimada con las líneas de código.
    Approximate(u64),
}

impl Complexity {
    pub fn value(self) -> u64 {
        match self {
            Self::Structural(value) | Self::Approximate(value) => value,
        }
    }

    /// Texto que explica de dónde sale el número.
    fn basis(self) -> &'static str {
        match self {
            Self::Structural(_) => "cognitive complexity",
            Self::Approximate(_) => "lines of code, approximate",
        }
    }

    fn is_structural(self) -> bool {
        matches!(self, Self::Structural(_))
    }
}

/// Cuadrante de un archivo según su churn y su complejidad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Quadrant {
    Hotspot,
    ActiveSimple,
    ComplexStable,
    Stable,
}

impl Quadrant {
    /// Nombre con el que el cuadrante se escribe en el informe.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hotspot => "hotspot",
            Self::ActiveSimple => "active_simple",
            Self::ComplexStable => "complex_stable",
            Self::Stable => "stable",
        }
    }
}

/// Rango percentil de cada valor, en el mismo orden que la entrada.
///
/// `p = (menores + 0,5 × iguales) / n`, con los valores redondeados a 9 cifras
/// significativas para que los empates sean estables. Siempre está en (0, 1); un solo
/// valor da 0,5 y los iguales reciben el mismo rango.
pub fn percentile_ranks(values: &[f64]) -> Vec<f64> {
    let rounded: Vec<f64> = values.iter().copied().map(round_significant).collect();
    let mut order: Vec<usize> = (0..rounded.len()).collect();
    order.sort_by(|a, b| rounded[*a].total_cmp(&rounded[*b]));

    let total = rounded.len() as f64;
    let mut ranks = vec![0.0; rounded.len()];
    let mut start = 0;
    while start < order.len() {
        let mut end = start;
        while end < order.len() && rounded[order[end]] == rounded[order[start]] {
            end += 1;
        }
        let rank = round6((start as f64 + (end - start) as f64 / 2.0) / total);
        for index in &order[start..end] {
            ranks[*index] = rank;
        }
        start = end;
    }
    ranks
}

/// Resultado del cálculo para un archivo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HotspotScore {
    pub complexity: Complexity,
    pub complexity_percentile: f64,
    pub churn_percentile: f64,
    pub score: f64,
    pub quadrant: Quadrant,
    /// Explicación en texto del cuadrante, con los dos percentiles y el umbral.
    pub reason: String,
}

/// Calcula los percentiles, el score y el cuadrante de cada archivo.
///
/// `files` contiene `(churn, complejidad)` de todos los archivos elegibles, aun
/// los de churn 0. El percentil de churn se calcula sobre todos; el de
/// complejidad, **dentro de cada grupo** de origen (estructural o aproximado).
/// El resultado sigue el orden de la entrada.
pub fn score_files(files: &[(f64, Complexity)], threshold: f64) -> Vec<HotspotScore> {
    let churn_ranks = percentile_ranks(&files.iter().map(|file| file.0).collect::<Vec<_>>());

    let mut complexity_ranks = vec![0.0; files.len()];
    let (structural, approximate): (Vec<usize>, Vec<usize>) =
        (0..files.len()).partition(|index| files[*index].1.is_structural());
    for members in [structural, approximate] {
        let values: Vec<f64> = members
            .iter()
            .map(|index| files[*index].1.value() as f64)
            .collect();
        for (member, rank) in members.iter().zip(percentile_ranks(&values)) {
            complexity_ranks[*member] = rank;
        }
    }

    files
        .iter()
        .enumerate()
        .map(|(index, (_, complexity))| {
            let churn_percentile = churn_ranks[index];
            let complexity_percentile = complexity_ranks[index];
            let quadrant = quadrant_of(churn_percentile, complexity_percentile, threshold);
            HotspotScore {
                complexity: *complexity,
                complexity_percentile,
                churn_percentile,
                score: round6(churn_percentile * complexity_percentile),
                quadrant,
                reason: reason(
                    quadrant,
                    churn_percentile,
                    complexity_percentile,
                    threshold,
                    complexity.basis(),
                ),
            }
        })
        .collect()
}

fn quadrant_of(churn: f64, complexity: f64, threshold: f64) -> Quadrant {
    match (churn >= threshold, complexity >= threshold) {
        (true, true) => Quadrant::Hotspot,
        (true, false) => Quadrant::ActiveSimple,
        (false, true) => Quadrant::ComplexStable,
        (false, false) => Quadrant::Stable,
    }
}

fn reason(quadrant: Quadrant, churn: f64, complexity: f64, threshold: f64, basis: &str) -> String {
    let (churn_relation, complexity_relation, joiner) = match quadrant {
        Quadrant::Hotspot => (">=", ">=", "and"),
        Quadrant::ActiveSimple => (">=", "<", "but"),
        Quadrant::ComplexStable => ("<", ">=", "but"),
        Quadrant::Stable => ("<", "<", "and"),
    };
    format!(
        "churn percentile {churn} {churn_relation} {threshold} {joiner} complexity percentile \
         {complexity} {complexity_relation} {threshold} ({basis})"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Umbral para el que están diseñados los datos de estas pruebas.
    const THRESHOLD: f64 = 0.75;

    fn lines(value: u64) -> Complexity {
        Complexity::Approximate(value)
    }

    #[test]
    fn req_07_percentiles_use_the_mid_rank_of_ties() {
        assert_eq!(percentile_ranks(&[]), Vec::<f64>::new());
        assert_eq!(percentile_ranks(&[42.0]), [0.5]);
        assert_eq!(
            percentile_ranks(&[1.0, 2.0, 3.0, 4.0]),
            [0.125, 0.375, 0.625, 0.875]
        );
        assert_eq!(
            percentile_ranks(&[4.0, 1.0, 3.0, 2.0]),
            [0.875, 0.125, 0.625, 0.375]
        );
        assert_eq!(
            percentile_ranks(&[1.0, 1.0, 2.0]),
            [0.333_333, 0.333_333, 0.833_333]
        );
        assert_eq!(percentile_ranks(&[7.0, 7.0, 7.0]), [0.5, 0.5, 0.5]);
    }

    #[test]
    fn req_07_values_that_differ_below_the_rounding_precision_tie_and_tiny_ones_still_order() {
        assert_eq!(percentile_ranks(&[1.0, 1.000_000_000_1]), [0.5, 0.5]);
        assert_eq!(
            percentile_ranks(&[2e-9, 1e-9, 3e-9]),
            [0.5, 0.166_667, 0.833_333]
        );
    }

    /// Ocho archivos con churn y complejidad que cubren los cuatro cuadrantes.
    fn eight_files() -> Vec<(f64, Complexity)> {
        // (rango de churn, rango de complejidad)
        let ranks = [
            (7, 7),
            (6, 0),
            (0, 6),
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 5),
        ];
        ranks
            .iter()
            .map(|(churn, complexity)| ((*churn + 1) as f64, lines((*complexity as u64 + 1) * 10)))
            .collect()
    }

    #[test]
    fn req_07_each_file_lands_in_the_quadrant_its_two_percentiles_say() {
        let files = eight_files();
        let scores = score_files(&files, THRESHOLD);
        let quadrants: Vec<Quadrant> = scores.iter().map(|s| s.quadrant).collect();
        assert_eq!(
            quadrants,
            [
                Quadrant::Hotspot,
                Quadrant::ActiveSimple,
                Quadrant::ComplexStable,
                Quadrant::Stable,
                Quadrant::Stable,
                Quadrant::Stable,
                Quadrant::Stable,
                Quadrant::Stable
            ]
        );
    }

    #[test]
    fn req_07_the_score_is_the_product_of_the_percentiles_and_the_reason_cites_them() {
        let files = eight_files();
        let scores = score_files(&files, THRESHOLD);
        let hotspot = &scores[0];
        assert_eq!(hotspot.churn_percentile, 0.9375);
        assert_eq!(hotspot.complexity_percentile, 0.9375);
        assert_eq!(hotspot.score, 0.878_906);
        assert_eq!(
            hotspot.reason,
            "churn percentile 0.9375 >= 0.75 and complexity percentile 0.9375 >= 0.75 \
             (lines of code, approximate)"
        );
        assert_eq!(
            scores[1].reason,
            "churn percentile 0.8125 >= 0.75 but complexity percentile 0.0625 < 0.75 \
             (lines of code, approximate)"
        );
        assert_eq!(
            scores[2].reason,
            "churn percentile 0.0625 < 0.75 but complexity percentile 0.8125 >= 0.75 \
             (lines of code, approximate)"
        );
        assert_eq!(
            scores[3].reason,
            "churn percentile 0.1875 < 0.75 and complexity percentile 0.1875 < 0.75 \
             (lines of code, approximate)"
        );
    }

    #[test]
    fn req_07_the_threshold_is_inclusive_and_configurable() {
        let files = [(1.0, lines(1)), (2.0, lines(2))];
        let at = score_files(&files, 0.75);
        assert_eq!(at[1].quadrant, Quadrant::Hotspot);
        let above = score_files(&files, 0.9);
        assert_eq!(above[1].quadrant, Quadrant::Stable);
    }

    #[test]
    fn req_07_files_without_churn_are_never_hotspots_or_active() {
        let mut files: Vec<(f64, Complexity)> = (0..9).map(|i| (0.0, lines(i * 10))).collect();
        files.push((5.0, lines(100)));
        let scores = score_files(&files, THRESHOLD);
        for score in &scores[..9] {
            assert!(score.churn_percentile <= 0.5);
            assert!(matches!(
                score.quadrant,
                Quadrant::ComplexStable | Quadrant::Stable
            ));
        }
        assert_eq!(scores[9].quadrant, Quadrant::Hotspot);
    }

    #[test]
    fn req_11_complexity_percentiles_are_computed_inside_each_group() {
        let files = [
            (1.0, Complexity::Approximate(10)),
            (2.0, Complexity::Approximate(20)),
            (3.0, Complexity::Structural(1)),
            (4.0, Complexity::Structural(2)),
            (5.0, Complexity::Structural(3)),
        ];
        let scores = score_files(&files, THRESHOLD);
        let percentiles: Vec<f64> = scores.iter().map(|s| s.complexity_percentile).collect();
        assert_eq!(percentiles, [0.25, 0.75, 0.166_667, 0.5, 0.833_333]);
        assert_eq!(scores[2].complexity, Complexity::Structural(1));
        assert!(scores[2].reason.ends_with("(cognitive complexity)"));
        assert!(scores[0].reason.ends_with("(lines of code, approximate)"));
    }

    #[test]
    fn req_07_the_default_threshold_is_the_ninetieth_percentile() {
        assert_eq!(DEFAULT_THRESHOLD, 0.9);
        let files = [
            (1.0, lines(1)),
            (2.0, lines(2)),
            (3.0, lines(3)),
            (4.0, lines(4)),
        ];
        // Con 4 archivos el mejor tiene 0,875: no llega a 0,9.
        assert_eq!(
            score_files(&files, DEFAULT_THRESHOLD)[3].quadrant,
            Quadrant::Stable
        );
        assert_eq!(
            score_files(&files, THRESHOLD)[3].quadrant,
            Quadrant::Hotspot
        );
    }

    #[test]
    fn req_07_quadrants_have_the_published_names() {
        assert_eq!(Quadrant::Hotspot.as_str(), "hotspot");
        assert_eq!(Quadrant::ActiveSimple.as_str(), "active_simple");
        assert_eq!(Quadrant::ComplexStable.as_str(), "complex_stable");
        assert_eq!(Quadrant::Stable.as_str(), "stable");
    }

    #[test]
    fn req_11_complexity_keeps_its_value_whatever_its_origin() {
        assert_eq!(Complexity::Approximate(120).value(), 120);
        assert_eq!(Complexity::Structural(7).value(), 7);
    }

    proptest! {
        #[test]
        fn req_07_percentiles_are_inside_the_open_unit_interval_and_monotone(
            values in proptest::collection::vec(0.0f64..1000.0, 1..40),
        ) {
            let ranks = percentile_ranks(&values);
            prop_assert_eq!(ranks.len(), values.len());
            for (i, a) in ranks.iter().enumerate() {
                prop_assert!(*a > 0.0 && *a < 1.0);
                for (j, b) in ranks.iter().enumerate() {
                    if round_significant(values[i]) < round_significant(values[j]) {
                        prop_assert!(a < b);
                    }
                    if round_significant(values[i]) == round_significant(values[j]) {
                        prop_assert_eq!(a, b);
                    }
                }
            }
        }

        #[test]
        fn req_07_a_zero_never_exceeds_the_half_rank(
            values in proptest::collection::vec(0.0f64..100.0, 1..40),
        ) {
            let mut with_zero = values;
            with_zero.push(0.0);
            let ranks = percentile_ranks(&with_zero);
            prop_assert!(ranks[with_zero.len() - 1] <= 0.5);
        }

        #[test]
        fn req_07_more_churn_never_lowers_the_score_of_a_file(
            others in proptest::collection::vec((0.0f64..100.0, 1u64..500), 1..20),
            churn in 0.0f64..100.0,
            extra in 0.0f64..100.0,
            lines_of_code in 1u64..500,
        ) {
            let mut files: Vec<(f64, Complexity)> =
                others.iter().map(|(c, l)| (*c, lines(*l))).collect();
            files.push((churn, lines(lines_of_code)));
            let before = score_files(&files, THRESHOLD).pop().unwrap();
            let last = files.len() - 1;
            files[last].0 = churn + extra;
            let after = score_files(&files, THRESHOLD).pop().unwrap();
            prop_assert!(after.score >= before.score);
            prop_assert!(after.churn_percentile >= before.churn_percentile);
        }
    }
}

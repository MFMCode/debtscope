//! Diseño de un *treemap* (función pura) con el algoritmo *squarified*.
//!
//! Referencia: M. Bruls, K. Huizing y J. van Wijk, «Squarified Treemaps».
//! No hay E/S ni estado global: el mismo `values` y `bounds` producen siempre
//! el mismo resultado.

use std::cmp::Ordering;

/// Un rectángulo en coordenadas de SVG (origen arriba a la izquierda).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    /// Área del rectángulo.
    pub fn area(&self) -> f64 {
        self.w * self.h
    }
}

/// Peor razón de aspecto `max(w/h, h/w)` entre las celdas con área > 0.
/// Devuelve `1.0` si no hay ninguna.
pub fn worst_aspect(cells: &[Rect]) -> f64 {
    cells
        .iter()
        .filter(|c| c.area() > 0.0 && c.w.is_finite() && c.h.is_finite())
        .map(|c| (c.w / c.h).max(c.h / c.w))
        .fold(1.0, f64::max)
}

/// Reparte `bounds` entre `values` con el algoritmo *squarified* (Bruls, Huizing y van Wijk).
/// Devuelve un rectángulo por valor, EN EL MISMO ORDEN que `values`.
///
/// - Si `values` no está ordenado de mayor a menor, se ordena internamente
///   (desempate por índice) y el resultado se devuelve en el orden original.
/// - Un valor no finito o ≤ 0 se sustituye por `1e-3 * media` de los válidos, y
///   ningún valor efectivo baja de ese mínimo; sin valores válidos todos valen 1.
/// - Con `bounds` degenerados (lado ≤ 0 o no finito) todas las celdas son
///   `Rect { x, y, w: 0, h: 0 }`.
pub fn squarify(values: &[f64], bounds: Rect) -> Vec<Rect> {
    let n = values.len();
    let degenerate = Rect {
        x: bounds.x,
        y: bounds.y,
        w: 0.0,
        h: 0.0,
    };
    let valid_bounds = bounds.x.is_finite()
        && bounds.y.is_finite()
        && bounds.w.is_finite()
        && bounds.h.is_finite()
        && bounds.w > 0.0
        && bounds.h > 0.0;
    if !valid_bounds {
        return vec![degenerate; n];
    }

    let weights = effective_weights(values);
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        let wa = weights.get(a).copied().unwrap_or(0.0);
        let wb = weights.get(b).copied().unwrap_or(0.0);
        wb.partial_cmp(&wa)
            .unwrap_or(Ordering::Equal)
            .then(a.cmp(&b))
    });

    // Áreas objetivo en el orden de reparto (descendente).
    let total: f64 = weights.iter().sum();
    let area = bounds.w * bounds.h;
    let areas: Vec<f64> = order
        .iter()
        .map(|&i| weights.get(i).copied().unwrap_or(0.0) / total * area)
        .collect();

    let placed = layout(&areas, bounds);

    let mut result = vec![degenerate; n];
    for (&orig, rect) in order.iter().zip(placed) {
        if let Some(slot) = result.get_mut(orig) {
            *slot = rect;
        }
    }
    result
}

/// Pesos efectivos normalizados al máximo (para evitar desbordes al sumar).
fn effective_weights(values: &[f64]) -> Vec<f64> {
    let n = values.len();
    let is_valid = |v: &f64| v.is_finite() && *v > 0.0;
    let valid_count = values.iter().filter(|v| is_valid(v)).count();
    if valid_count == 0 {
        return vec![1.0; n];
    }
    let max_valid = values.iter().copied().filter(is_valid).fold(0.0, f64::max);
    // Se normaliza antes de promediar para que ni la suma ni la media desborden.
    let scaled: Vec<f64> = values
        .iter()
        .map(|v| if is_valid(v) { v / max_valid } else { 0.0 })
        .collect();
    let mean = scaled.iter().sum::<f64>() / valid_count as f64;
    let floor = (1e-3 * mean).max(f64::MIN_POSITIVE);
    scaled.iter().map(|&v| v.max(floor)).collect()
}

/// Peor razón de aspecto de una fila de suma `sum`, máximo `max` y mínimo `min`
/// colocada sobre un lado de longitud `short`.
fn row_worst(sum: f64, max: f64, min: f64, short: f64) -> f64 {
    let s2 = sum * sum;
    let l2 = short * short;
    (l2 * max / s2).max(s2 / (l2 * min))
}

/// Coloca las áreas (ya ordenadas de mayor a menor) dentro de `bounds`.
/// Devuelve un rectángulo por área, en el mismo orden.
fn layout(areas: &[f64], bounds: Rect) -> Vec<Rect> {
    let n = areas.len();
    let mut out = Vec::with_capacity(n);
    let mut rem = bounds;
    let mut start = 0;

    while start < n {
        // Las filas se apoyan en el lado corto del espacio restante.
        let column = rem.w >= rem.h;
        let (short, long) = if column {
            (rem.h, rem.w)
        } else {
            (rem.w, rem.h)
        };

        // Se añaden celdas a la fila mientras no empeore la peor razón de aspecto.
        let mut count = 0;
        let mut sum = 0.0;
        let mut min = f64::INFINITY;
        let mut max = 0.0_f64;
        let mut worst = f64::INFINITY;
        for &a in areas.iter().skip(start) {
            let new_sum = sum + a;
            let new_max = max.max(a);
            let new_min = min.min(a);
            let new_worst = row_worst(new_sum, new_max, new_min, short);
            if count > 0 && new_worst > worst {
                break;
            }
            count += 1;
            sum = new_sum;
            max = new_max;
            min = new_min;
            worst = new_worst;
        }

        let is_last_row = start + count >= n;
        // La última fila absorbe el error de redondeo del lado largo.
        let thickness = if is_last_row || short <= 0.0 {
            long
        } else {
            (sum / short).min(long)
        };

        let mut pos = 0.0;
        for (k, &a) in areas.iter().skip(start).take(count).enumerate() {
            let remaining = (short - pos).max(0.0);
            // La última celda de la fila absorbe el error de redondeo del lado corto.
            let len = if k + 1 == count || thickness <= 0.0 {
                remaining
            } else {
                (a / thickness).min(remaining)
            };
            out.push(if column {
                Rect {
                    x: rem.x,
                    y: rem.y + pos,
                    w: thickness,
                    h: len,
                }
            } else {
                Rect {
                    x: rem.x + pos,
                    y: rem.y,
                    w: len,
                    h: thickness,
                }
            });
            pos += len;
        }

        if column {
            rem.x += thickness;
            rem.w = (rem.w - thickness).max(0.0);
        } else {
            rem.y += thickness;
            rem.h = (rem.h - thickness).max(0.0);
        }
        start += count;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::time::Instant;

    const EPS: f64 = 1e-6;

    fn bounds(w: f64, h: f64) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            w,
            h,
        }
    }

    /// Valores efectivos según el contrato (para comprobar proporcionalidad).
    fn effective(values: &[f64]) -> Vec<f64> {
        let valid: Vec<f64> = values
            .iter()
            .copied()
            .filter(|v| v.is_finite() && *v > 0.0)
            .collect();
        if valid.is_empty() {
            return vec![1.0; values.len()];
        }
        let floor = 1e-3 * valid.iter().sum::<f64>() / valid.len() as f64;
        values
            .iter()
            .map(|&v| {
                if v.is_finite() && v > 0.0 {
                    v.max(floor)
                } else {
                    floor
                }
            })
            .collect()
    }

    fn inside(c: &Rect, b: &Rect) -> bool {
        c.x >= b.x - EPS
            && c.y >= b.y - EPS
            && c.x + c.w <= b.x + b.w + EPS
            && c.y + c.h <= b.y + b.h + EPS
    }

    fn overlap(a: &Rect, b: &Rect) -> bool {
        let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
        let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
        ox > EPS && oy > EPS
    }

    fn check_invariants(values: &[f64], b: Rect, cells: &[Rect]) -> Result<(), String> {
        if cells.len() != values.len() {
            return Err("longitud distinta".into());
        }
        if values.is_empty() {
            return Ok(());
        }
        for c in cells {
            if !inside(c, &b) {
                return Err(format!("fuera de bounds: {c:?}"));
            }
            if c.w < 0.0 || c.h < 0.0 {
                return Err(format!("tamaño negativo: {c:?}"));
            }
        }
        for (i, a) in cells.iter().enumerate() {
            for (j, c) in cells.iter().enumerate().skip(i + 1) {
                if overlap(a, c) {
                    return Err(format!("solape {i} y {j}: {a:?} {c:?}"));
                }
            }
        }
        let sum: f64 = cells.iter().map(Rect::area).sum();
        let rel = (sum - b.area()).abs() / b.area();
        if rel >= 1e-9 {
            return Err(format!("suma de áreas con error relativo {rel}"));
        }
        let eff = effective(values);
        let total: f64 = eff.iter().sum();
        for (c, e) in cells.iter().zip(&eff) {
            let expected = e / total * b.area();
            if (c.area() - expected).abs() > 1e-6 * b.area() {
                return Err(format!("área {} != esperada {expected}", c.area()));
            }
        }
        Ok(())
    }

    #[test]
    fn req_17_treemap_empty_returns_empty() {
        assert!(squarify(&[], bounds(100.0, 100.0)).is_empty());
    }

    #[test]
    fn req_17_treemap_single_cell_fills_bounds() {
        let b = Rect {
            x: 5.0,
            y: 7.0,
            w: 300.0,
            h: 200.0,
        };
        assert_eq!(squarify(&[42.0], b), vec![b]);
    }

    #[test]
    fn req_17_treemap_two_equal_values_split_in_half() {
        let cells = squarify(&[1.0, 1.0], bounds(200.0, 100.0));
        assert_eq!(cells.len(), 2);
        for c in &cells {
            assert!((c.area() - 10_000.0).abs() < 1e-6);
        }
        assert!(check_invariants(&[1.0, 1.0], bounds(200.0, 100.0), &cells).is_ok());
    }

    #[test]
    fn req_17_treemap_extreme_ratio_has_no_zero_area_cell() {
        let values = [1e9, 1e6, 1.0, 1.0, 1.0];
        let b = bounds(800.0, 600.0);
        let cells = squarify(&values, b);
        assert!(cells.iter().all(|c| c.area() > 0.0), "{cells:?}");
        assert_eq!(check_invariants(&values, b, &cells), Ok(()));
    }

    #[test]
    fn req_17_treemap_degenerate_bounds_give_zero_rects() {
        let bad = [
            bounds(0.0, 100.0),
            bounds(100.0, 0.0),
            bounds(-1.0, 100.0),
            bounds(f64::NAN, 100.0),
            bounds(100.0, f64::INFINITY),
        ];
        for b in bad {
            let cells = squarify(&[3.0, 2.0, 1.0], b);
            assert_eq!(cells.len(), 3);
            assert!(cells.iter().all(|c| c.w == 0.0 && c.h == 0.0));
            assert!(cells.iter().all(|c| c.x == b.x || c.x.is_nan()));
        }
    }

    #[test]
    fn req_17_treemap_invalid_values_are_replaced() {
        let values = [
            10.0,
            f64::NAN,
            -5.0,
            0.0,
            f64::INFINITY,
            f64::NEG_INFINITY,
            5.0,
        ];
        let b = bounds(400.0, 300.0);
        let cells = squarify(&values, b);
        assert!(cells.iter().all(|c| c.area() > 0.0), "{cells:?}");
        assert_eq!(check_invariants(&values, b, &cells), Ok(()));
    }

    #[test]
    fn req_17_treemap_all_invalid_values_share_equally() {
        let values = [f64::NAN, -1.0, 0.0];
        let b = bounds(300.0, 100.0);
        let cells = squarify(&values, b);
        for c in &cells {
            assert!((c.area() - 10_000.0).abs() < 1e-6);
        }
    }

    #[test]
    fn req_17_treemap_unsorted_values_keep_original_order() {
        let values = [1.0, 8.0, 3.0, 8.0, 2.0];
        let b = bounds(500.0, 400.0);
        let cells = squarify(&values, b);
        assert_eq!(check_invariants(&values, b, &cells), Ok(()));
        assert!(cells[1].area() > cells[2].area());
        assert!((cells[1].area() - cells[3].area()).abs() < 1e-6);
        assert!(cells[0].area() < cells[4].area());
    }

    #[test]
    fn req_17_treemap_paper_example() {
        let values = [6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0];
        let b = bounds(600.0, 400.0);
        let cells = squarify(&values, b);
        assert_eq!(check_invariants(&values, b, &cells), Ok(()));
        let total: f64 = values.iter().sum();
        for (c, v) in cells.iter().zip(values) {
            assert!((c.area() - v / total * b.area()).abs() < 1e-6);
        }
        let worst = worst_aspect(&cells);
        assert!(worst < 3.0, "peor aspecto {worst}");
    }

    #[test]
    fn req_17_treemap_worst_aspect_defaults_to_one() {
        assert_eq!(worst_aspect(&[]), 1.0);
        assert_eq!(worst_aspect(&[bounds(0.0, 5.0)]), 1.0);
        assert_eq!(worst_aspect(&[bounds(4.0, 1.0), bounds(1.0, 2.0)]), 4.0);
    }

    #[test]
    fn req_17_treemap_performance_300_cells() {
        let values: Vec<f64> = (1..=300).rev().map(f64::from).collect();
        let start = Instant::now();
        let cells = squarify(&values, bounds(1200.0, 800.0));
        let elapsed = start.elapsed();
        assert_eq!(cells.len(), 300);
        assert!(elapsed.as_millis() < 50, "tardó {elapsed:?}");
    }

    #[test]
    fn req_17_treemap_performance_100k_cells_terminates() {
        let values: Vec<f64> = (1..=100_000).rev().map(f64::from).collect();
        let start = Instant::now();
        let cells = squarify(&values, bounds(1920.0, 1080.0));
        assert_eq!(cells.len(), 100_000);
        assert!(start.elapsed().as_secs() < 10);
        assert!(cells.iter().all(|c| c.w.is_finite() && c.h.is_finite()));
    }

    proptest! {
        #[test]
        fn req_17_treemap_properties_sorted(
            mut values in proptest::collection::vec(1e-6f64..=1e6, 0..=200),
            w in 1.0f64..5000.0,
            h in 1.0f64..5000.0,
        ) {
            values.sort_by(|a, b| b.total_cmp(a));
            let b = Rect { x: 10.0, y: -20.0, w, h };
            let cells = squarify(&values, b);
            prop_assert_eq!(check_invariants(&values, b, &cells), Ok(()));
            prop_assert_eq!(&cells, &squarify(&values, b));
        }

        #[test]
        fn req_17_treemap_properties_unsorted_keep_order(
            values in proptest::collection::vec(1e-3f64..=1e6, 1..=200),
            w in 1.0f64..5000.0,
            h in 1.0f64..5000.0,
        ) {
            let b = Rect { x: 0.0, y: 0.0, w, h };
            let cells = squarify(&values, b);
            // La proporcionalidad por índice implica el mismo orden de salida.
            prop_assert_eq!(check_invariants(&values, b, &cells), Ok(()));
            prop_assert_eq!(&cells, &squarify(&values, b));
        }
    }

    /// Los diseños de referencia salen de una implementación independiente del algoritmo de
    /// Bruls et al. (el primero es el ejemplo del artículo); fijan la razón de aspecto de
    /// cada fila y el reparto de los lados.
    fn assert_layout(values: &[f64], w: f64, h: f64, expected: &[(f64, f64, f64, f64)]) {
        let cells = squarify(values, bounds(w, h));
        assert_eq!(cells.len(), expected.len());
        for (cell, (x, y, cw, ch)) in cells.iter().zip(expected) {
            let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
            assert!(
                close(cell.x, *x) && close(cell.y, *y) && close(cell.w, *cw) && close(cell.h, *ch),
                "{cell:?} != {:?}",
                (x, y, cw, ch)
            );
        }
    }

    #[test]
    fn req_17_the_layout_of_the_paper_example_is_exact() {
        assert_layout(
            &[6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0],
            6.0,
            4.0,
            &[
                (0.0, 0.0, 3.0, 2.0),
                (0.0, 2.0, 3.0, 2.0),
                (3.0, 0.0, 1.714285714286, 2.333333333333),
                (4.714285714286, 0.0, 1.285714285714, 2.333333333333),
                (3.0, 2.333333333333, 1.2, 1.666666666667),
                (4.2, 2.333333333333, 1.2, 1.666666666667),
                (5.4, 2.333333333333, 0.6, 1.666666666667),
            ],
        );
    }

    #[test]
    fn req_17_the_layout_of_ten_decreasing_values_in_a_wide_canvas_is_exact() {
        assert_layout(
            &[10.0, 9.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0],
            100.0,
            60.0,
            &[
                (0.0, 0.0, 34.545454545455, 31.578947368421),
                (0.0, 31.578947368421, 34.545454545455, 28.421052631579),
                (34.545454545455, 0.0, 27.272727272727, 32.0),
                (34.545454545455, 32.0, 27.272727272727, 28.0),
                (61.818181818182, 0.0, 20.826446280992, 31.428571428571),
                (82.644628099174, 0.0, 17.355371900826, 31.428571428571),
                (
                    61.818181818182,
                    31.428571428571,
                    15.272727272727,
                    28.571428571429,
                ),
                (
                    77.090909090909,
                    31.428571428571,
                    22.909090909091,
                    14.285714285714,
                ),
                (
                    77.090909090909,
                    45.714285714286,
                    15.272727272727,
                    14.285714285714,
                ),
                (
                    92.363636363636,
                    45.714285714286,
                    7.636363636364,
                    14.285714285714,
                ),
            ],
        );
    }

    #[test]
    fn req_17_four_equal_values_make_four_equal_squares() {
        assert_layout(
            &[5.0; 4],
            8.0,
            8.0,
            &[
                (0.0, 0.0, 4.0, 4.0),
                (0.0, 4.0, 4.0, 4.0),
                (4.0, 0.0, 4.0, 4.0),
                (4.0, 4.0, 4.0, 4.0),
            ],
        );
    }

    #[test]
    fn req_17_a_cell_that_does_not_worsen_the_row_joins_it() {
        // Con un empate en la peor razón de aspecto, la fila crece.
        assert_layout(
            &[8.0, 8.0, 8.0],
            6.0,
            4.0,
            &[
                (0.0, 0.0, 4.0, 2.0),
                (0.0, 2.0, 4.0, 2.0),
                (4.0, 0.0, 2.0, 4.0),
            ],
        );
        assert_layout(
            &[8.0, 2.0, 2.0],
            9.0,
            3.0,
            &[
                (0.0, 0.0, 6.0, 3.0),
                (6.0, 0.0, 3.0, 1.5),
                (6.0, 1.5, 3.0, 1.5),
            ],
        );
    }

    #[test]
    fn req_17_values_near_the_float_limit_keep_their_proportions() {
        let cells = squarify(&[1e200, 5e199, 5e199], bounds(10.0, 10.0));
        let areas: Vec<f64> = cells.iter().map(Rect::area).collect();
        assert!(areas.iter().all(|a| a.is_finite()));
        assert!((areas[0] - 50.0).abs() < 1e-6 && (areas[1] - 25.0).abs() < 1e-6);
    }
}

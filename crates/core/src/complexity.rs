//! Tipos de la complejidad cognitiva por archivo y su agregación.
//!
//! El cálculo sobre el árbol sintáctico vive en `debtscope-structure`; aquí
//! solo está el resultado, que es puro y no depende de ninguna gramática.

use std::cmp::Ordering;

use serde::Serialize;

/// Funciones que conserva cada archivo para las más complejas del informe.
pub const TOP_PER_FILE: usize = 20;

/// Nombre de la unidad que agrupa el código fuera de cualquier función.
pub const MODULE_NAME: &str = "<module>";

/// Complejidad de una unidad con el lugar donde empieza.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FunctionComplexity {
    pub name: String,
    /// Línea de inicio, desde 1.
    pub line: u32,
    pub value: u64,
    /// Líneas desde la primera hasta la última de la función, ambas incluidas. No hay
    /// para `<module>`, que no es un bloque contiguo. Métrica extra (REQ-12): no
    /// interviene en ningún score.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<u32>,
    /// Nivel más profundo que alcanza la unidad: cada estructura o función anidada abre
    /// uno. Métrica extra (REQ-12): no interviene en ningún score.
    pub max_nesting: u64,
}

/// Mayor valor primero; a igualdad, la que empieza antes y después el nombre,
/// para que el resultado no dependa del orden en que llegan las unidades.
fn rank(a: &FunctionComplexity, b: &FunctionComplexity) -> Ordering {
    b.value
        .cmp(&a.value)
        .then(a.line.cmp(&b.line))
        .then_with(|| a.name.cmp(&b.name))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    /// Función de nivel superior (las anidadas suman a la que las contiene).
    Function,
    /// El código que queda fuera de cualquier función.
    Module,
}

/// Unidad medida por el motor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub kind: UnitKind,
    pub function: FunctionComplexity,
}

/// Resultado del motor para un archivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStructure {
    /// Suma de todas las unidades, saturada.
    pub value: u64,
    /// Funciones de nivel superior; no cuenta `<module>`.
    pub functions: u32,
    /// La unidad de mayor valor; `None` si el archivo vale 0.
    pub worst: Option<FunctionComplexity>,
    /// Hasta [`TOP_PER_FILE`] unidades con valor mayor que 0, de más a menos
    /// complejas. Acota la memoria del informe.
    pub top: Vec<FunctionComplexity>,
    /// El archivo tenía errores de sintaxis: el valor cubre lo que se entendió.
    pub partial: bool,
}

impl FileStructure {
    pub fn from_units(units: impl IntoIterator<Item = Unit>, partial: bool) -> Self {
        let mut value = 0u64;
        let mut functions = 0u32;
        let mut ranked = Vec::new();
        for unit in units {
            value = value.saturating_add(unit.function.value);
            if unit.kind == UnitKind::Function {
                functions = functions.saturating_add(1);
            }
            if unit.function.value > 0 {
                ranked.push(unit.function);
            }
        }
        ranked.sort_by(rank);
        ranked.truncate(TOP_PER_FILE);
        Self {
            value,
            functions,
            worst: ranked.first().cloned(),
            top: ranked,
            partial,
        }
    }
}

/// Por qué un archivo de código no tiene complejidad estructural.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApproxReason {
    /// El lenguaje no tiene gramática.
    NoGrammar,
    /// La gramática existe pero no se compiló.
    FeatureDisabled,
    /// El análisis superó el límite de tiempo.
    Timeout,
}

/// Lo que devuelve el motor para un archivo de código.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Structure {
    Parsed(FileStructure),
    Unavailable(ApproxReason),
}

/// Complejidad de un archivo tal como se publica en el informe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FileComplexity {
    Structural {
        value: u64,
        functions: u32,
        worst: Option<FunctionComplexity>,
        partial: bool,
    },
    /// Estimada con las líneas de código.
    Approximate { value: u64, reason: ApproxReason },
}

impl Structure {
    /// `code_lines` es el valor de respaldo cuando no hay análisis estructural.
    pub fn into_complexity(self, code_lines: u64) -> FileComplexity {
        match self {
            Self::Parsed(s) => FileComplexity::Structural {
                value: s.value,
                functions: s.functions,
                worst: s.worst,
                partial: s.partial,
            },
            Self::Unavailable(reason) => FileComplexity::Approximate {
                value: code_lines,
                reason,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    fn func(name: &str, line: u32, value: u64) -> Unit {
        Unit {
            kind: UnitKind::Function,
            function: FunctionComplexity {
                name: name.to_string(),
                line,
                value,
                lines: Some(1),
                max_nesting: 0,
            },
        }
    }

    fn module(line: u32, value: u64) -> Unit {
        Unit {
            kind: UnitKind::Module,
            function: FunctionComplexity {
                name: MODULE_NAME.to_string(),
                line,
                value,
                lines: None,
                max_nesting: 0,
            },
        }
    }

    fn named(structure: &FileStructure) -> Vec<(&str, u32, u64)> {
        structure
            .top
            .iter()
            .map(|f| (f.name.as_str(), f.line, f.value))
            .collect()
    }

    #[test]
    fn req_10_file_value_is_the_sum_of_functions_and_module() {
        let s = FileStructure::from_units(
            [
                func("a", 1, 3),
                func("b", 10, 0),
                func("c", 20, 5),
                module(40, 1),
            ],
            false,
        );
        assert_eq!(s.value, 9);
        assert_eq!(s.functions, 3);
        assert_eq!(
            s.worst,
            Some(FunctionComplexity {
                name: "c".into(),
                line: 20,
                value: 5,
                lines: Some(1),
                max_nesting: 0
            })
        );
        assert!(!s.partial);
    }

    #[test]
    fn req_10_the_module_unit_can_be_the_worst_but_is_not_a_function() {
        let s = FileStructure::from_units([func("a", 1, 2), module(5, 6)], false);
        assert_eq!(s.functions, 1);
        assert_eq!(s.worst.unwrap().name, MODULE_NAME);
    }

    #[test]
    fn req_10_a_tie_for_worst_goes_to_the_function_that_starts_first() {
        let s = FileStructure::from_units([func("late", 30, 4), func("early", 8, 4)], false);
        assert_eq!(s.worst.unwrap().name, "early");
        let s = FileStructure::from_units([func("early", 8, 4), func("late", 30, 4)], false);
        assert_eq!(s.worst.unwrap().name, "early");
    }

    #[test]
    fn req_10_a_tie_on_the_same_line_is_broken_by_name() {
        let s = FileStructure::from_units([func("b", 1, 4), func("a", 1, 4)], false);
        assert_eq!(s.worst.unwrap().name, "a");
    }

    #[test]
    fn req_10_without_units_or_with_only_zero_valued_ones_there_is_no_worst() {
        let empty = FileStructure::from_units([], false);
        assert_eq!((empty.value, empty.functions), (0, 0));
        assert_eq!(empty.worst, None);
        assert!(empty.top.is_empty());

        let flat = FileStructure::from_units([func("a", 1, 0), func("b", 2, 0)], true);
        assert_eq!((flat.value, flat.functions, flat.partial), (0, 2, true));
        assert_eq!(flat.worst, None);
        assert!(flat.top.is_empty());
    }

    #[test]
    fn req_10_the_sum_saturates_instead_of_overflowing() {
        let s = FileStructure::from_units(
            [func("a", 1, u64::MAX - 1), func("b", 2, 5), module(3, 7)],
            false,
        );
        assert_eq!(s.value, u64::MAX);
    }

    #[test]
    fn req_10_top_keeps_the_twenty_largest_by_value_then_line() {
        let units: Vec<Unit> = (1..=30)
            .map(|i| func(&format!("f{i}"), i, u64::from(i % 5) + 1))
            .collect();
        let s = FileStructure::from_units(units, false);
        assert_eq!(s.top.len(), TOP_PER_FILE);
        assert_eq!(s.top.len(), 20);
        assert!(s.top.windows(2).all(|w| {
            let (a, b) = (&w[0], &w[1]);
            a.value > b.value || (a.value == b.value && a.line < b.line)
        }));
        // 6 funciones de valor 5, 6 de valor 4, 6 de valor 3 y 2 de las 6 de valor 2.
        assert_eq!(named(&s)[0], ("f4", 4, 5));
        assert_eq!(s.top.last().unwrap().value, 2);
        assert_eq!(s.top.iter().filter(|f| f.value == 2).count(), 2);
    }

    #[test]
    fn req_10_top_includes_the_module_and_omits_zero_valued_units() {
        let s = FileStructure::from_units([func("a", 1, 0), func("b", 2, 1), module(9, 2)], false);
        assert_eq!(named(&s), [(MODULE_NAME, 9, 2), ("b", 2, 1)]);
    }

    #[test]
    fn req_11_an_unavailable_structure_is_approximate_with_the_lines_of_code() {
        let c = Structure::Unavailable(ApproxReason::NoGrammar).into_complexity(30);
        assert_eq!(
            c,
            FileComplexity::Approximate {
                value: 30,
                reason: ApproxReason::NoGrammar
            }
        );
    }

    #[test]
    fn req_11_a_parsed_structure_is_structural_and_drops_the_top_list() {
        let s = FileStructure::from_units([func("a", 4, 7)], true);
        let c = Structure::Parsed(s).into_complexity(999);
        assert_eq!(
            c,
            FileComplexity::Structural {
                value: 7,
                functions: 1,
                worst: Some(FunctionComplexity {
                    name: "a".into(),
                    line: 4,
                    value: 7,
                    lines: Some(1),
                    max_nesting: 0
                }),
                partial: true,
            }
        );
    }

    #[test]
    fn req_12_the_extra_metrics_serialize_with_lines_only_when_there_are_some() {
        let function = FunctionComplexity {
            name: "f".into(),
            line: 3,
            value: 5,
            lines: Some(9),
            max_nesting: 2,
        };
        assert_eq!(
            serde_json::to_value(&function).unwrap(),
            json!({"name": "f", "line": 3, "value": 5, "lines": 9, "max_nesting": 2})
        );
        let module = FunctionComplexity {
            lines: None,
            ..function
        };
        assert_eq!(
            serde_json::to_value(&module).unwrap(),
            json!({"name": "f", "line": 3, "value": 5, "max_nesting": 2})
        );
    }

    #[test]
    fn req_12_the_extra_metrics_do_not_take_part_in_the_ranking() {
        // Mismo valor, línea y nombre: las métricas extra no desempatan ni reordenan.
        let with = |lines: Option<u32>, nesting: u64| Unit {
            kind: UnitKind::Function,
            function: FunctionComplexity {
                name: "f".into(),
                line: 1,
                value: 3,
                lines,
                max_nesting: nesting,
            },
        };
        let a = FileStructure::from_units([with(Some(1), 9), func("g", 2, 3)], false);
        let b = FileStructure::from_units([with(Some(50), 0), func("g", 2, 3)], false);
        let names = |s: &FileStructure| s.top.iter().map(|f| f.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&a), names(&b));
        assert_eq!((a.value, a.functions), (b.value, b.functions));
    }

    #[test]
    fn req_11_serializes_with_the_shape_of_the_spec() {
        let structural = FileComplexity::Structural {
            value: 7,
            functions: 2,
            worst: Some(FunctionComplexity {
                name: "parse".into(),
                line: 12,
                value: 5,
                lines: Some(20),
                max_nesting: 2,
            }),
            partial: false,
        };
        assert_eq!(
            serde_json::to_value(&structural).unwrap(),
            json!({"kind": "structural", "value": 7, "functions": 2,
                   "worst": {"name": "parse", "line": 12, "value": 5, "lines": 20, "max_nesting": 2},
                   "partial": false})
        );
        let flat = FileComplexity::Structural {
            value: 0,
            functions: 0,
            worst: None,
            partial: false,
        };
        assert_eq!(serde_json::to_value(&flat).unwrap()["worst"], json!(null));
        for (reason, text) in [
            (ApproxReason::NoGrammar, "no_grammar"),
            (ApproxReason::FeatureDisabled, "feature_disabled"),
            (ApproxReason::Timeout, "timeout"),
        ] {
            assert_eq!(
                serde_json::to_value(FileComplexity::Approximate { value: 30, reason }).unwrap(),
                json!({"kind": "approximate", "value": 30, "reason": text})
            );
        }
    }

    fn unit_strategy() -> impl Strategy<Value = Unit> {
        (0u32..40, 0u64..50, 0u32..5, any::<bool>()).prop_map(|(line, value, name, is_module)| {
            if is_module {
                module(line + 1, value)
            } else {
                func(&format!("f{name}"), line + 1, value)
            }
        })
    }

    proptest! {
        #[test]
        fn req_10_the_result_does_not_depend_on_the_order_of_the_units(
            units in proptest::collection::vec(unit_strategy(), 0..60),
            seed in any::<u64>(),
        ) {
            let mut shuffled = units.clone();
            let mut state = seed | 1;
            for i in (1..shuffled.len()).rev() {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                shuffled.swap(i, usize::try_from(state % (i as u64 + 1)).unwrap());
            }
            prop_assert_eq!(
                FileStructure::from_units(units, false),
                FileStructure::from_units(shuffled, false)
            );
        }

        #[test]
        fn req_10_worst_is_the_maximum_and_the_value_is_the_sum(
            units in proptest::collection::vec(unit_strategy(), 0..60),
        ) {
            let sum: u64 = units.iter().map(|u| u.function.value).sum();
            let max = units.iter().map(|u| u.function.value).max().unwrap_or(0);
            let s = FileStructure::from_units(units, false);
            prop_assert_eq!(s.value, sum);
            prop_assert_eq!(s.worst.map_or(0, |w| w.value), max);
            prop_assert!(s.top.len() <= TOP_PER_FILE);
        }
    }
}

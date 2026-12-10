//! Compilación de una tabla contra su gramática.
//!
//! Cada nombre se busca en la gramática: si no existe, es un error de la tabla
//! y no una puntuación silenciosamente distinta. El resultado se indexa por
//! identificador de nodo, de modo que el recorrido no compara cadenas.

use std::collections::{HashMap, HashSet};
use std::num::NonZeroU16;

use thiserror::Error;
use tree_sitter::Language;

use crate::table::{LabelRule, NameSource, Table};

/// Identificador de un campo de la gramática.
pub type FieldId = NonZeroU16;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CompileError {
    #[error("table section `{section}`: node `{name}` does not exist in the grammar")]
    UnknownNode { section: &'static str, name: String },
    #[error("table section `{section}`: field `{name}` does not exist in the grammar")]
    UnknownField { section: &'static str, name: String },
    #[error("table section `{section}`: `{name}` appears more than once")]
    Duplicate { section: &'static str, name: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameFrom {
    Field(FieldId),
    ParentField { parent: Vec<u16>, field: FieldId },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionRole {
    pub names: Vec<NameFrom>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructRole {
    pub requires_field: Option<FieldId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Label {
    Field(FieldId),
    Child(Vec<u16>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jump {
    /// Identificadores de las palabras permitidas; vacío, cualquiera.
    pub keywords: Vec<u16>,
    pub label: Label,
}

/// Todo lo que la tabla dice de un tipo de nodo.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Role {
    pub function: Option<FunctionRole>,
    pub structural: Option<StructRole>,
    pub if_like: bool,
    pub hybrid: bool,
    pub jump: Option<Jump>,
    pub logical: bool,
    pub logical_op: bool,
    pub transparent: bool,
    pub opaque: bool,
}

static NO_ROLE: Role = Role {
    function: None,
    structural: None,
    if_like: false,
    hybrid: false,
    jump: None,
    logical: false,
    logical_op: false,
    transparent: false,
    opaque: false,
};

/// Tabla compilada: un [`Role`] por identificador de nodo.
#[derive(Debug, Clone)]
pub struct Compiled {
    roles: Vec<Role>,
}

impl Compiled {
    /// El papel de un tipo de nodo; los que la tabla no menciona no tienen ninguno.
    pub fn role(&self, kind_id: u16) -> &Role {
        self.roles.get(usize::from(kind_id)).unwrap_or(&NO_ROLE)
    }
}

/// Los nodos visibles de la gramática por nombre. Un mismo nombre puede ser un
/// nodo con nombre y un *token* anónimo, y se registran todos.
struct Names<'a> {
    language: &'a Language,
    ids: HashMap<&'a str, Vec<u16>>,
}

impl<'a> Names<'a> {
    fn new(language: &'a Language) -> Self {
        let count = u16::try_from(language.node_kind_count()).unwrap_or(u16::MAX);
        let mut ids: HashMap<&str, Vec<u16>> = HashMap::new();
        for id in 0..count {
            if !language.node_kind_is_visible(id) {
                continue;
            }
            if let Some(name) = language.node_kind_for_id(id) {
                ids.entry(name).or_default().push(id);
            }
        }
        Self { language, ids }
    }

    fn kinds(&self, section: &'static str, name: &str) -> Result<Vec<u16>, CompileError> {
        self.ids
            .get(name)
            .cloned()
            .ok_or_else(|| CompileError::UnknownNode {
                section,
                name: name.to_string(),
            })
    }

    fn field(&self, section: &'static str, name: &str) -> Result<FieldId, CompileError> {
        self.language
            .field_id_for_name(name)
            .ok_or_else(|| CompileError::UnknownField {
                section,
                name: name.to_string(),
            })
    }
}

fn once<'a>(
    seen: &mut HashSet<&'a str>,
    section: &'static str,
    name: &'a str,
) -> Result<(), CompileError> {
    if seen.insert(name) {
        Ok(())
    } else {
        Err(CompileError::Duplicate {
            section,
            name: name.to_string(),
        })
    }
}

/// Valida la tabla contra la gramática y la convierte en un vector por nodo.
pub fn compile(language: &Language, table: &Table) -> Result<Compiled, CompileError> {
    let names = Names::new(language);
    let mut roles = vec![Role::default(); language.node_kind_count()];
    let mut apply = |ids: &[u16], set: &dyn Fn(&mut Role)| {
        for id in ids {
            if let Some(role) = roles.get_mut(usize::from(*id)) {
                set(role);
            }
        }
    };

    let mut seen = HashSet::new();
    for rule in table.functions {
        once(&mut seen, "functions", rule.kind)?;
        let mut sources = Vec::new();
        for source in rule.name {
            sources.push(match source {
                NameSource::Field(field) => NameFrom::Field(names.field("functions", field)?),
                NameSource::ParentField { parent, field } => NameFrom::ParentField {
                    parent: names.kinds("functions", parent)?,
                    field: names.field("functions", field)?,
                },
            });
        }
        let role = FunctionRole { names: sources };
        apply(&names.kinds("functions", rule.kind)?, &|r| {
            r.function = Some(role.clone());
        });
    }

    let mut seen = HashSet::new();
    for rule in table.structural {
        once(&mut seen, "structural", rule.kind)?;
        let requires_field = rule
            .requires_field
            .map(|field| names.field("structural", field))
            .transpose()?;
        apply(&names.kinds("structural", rule.kind)?, &|r| {
            r.structural = Some(StructRole { requires_field });
        });
    }

    for kind in table.if_like {
        apply(&names.kinds("if_like", kind)?, &|r| r.if_like = true);
    }
    for kind in table.hybrid {
        apply(&names.kinds("hybrid", kind)?, &|r| r.hybrid = true);
    }

    let mut seen = HashSet::new();
    for rule in table.jumps {
        once(&mut seen, "jumps", rule.kind)?;
        let mut keywords = Vec::new();
        for keyword in rule.keywords {
            keywords.extend(names.kinds("jumps", keyword)?);
        }
        let label = match rule.label {
            LabelRule::Field(field) => Label::Field(names.field("jumps", field)?),
            LabelRule::ChildKind(kind) => Label::Child(names.kinds("jumps", kind)?),
        };
        let jump = Jump { keywords, label };
        apply(&names.kinds("jumps", rule.kind)?, &|r| {
            r.jump = Some(jump.clone());
        });
    }

    for kind in table.logical {
        apply(&names.kinds("logical", kind)?, &|r| r.logical = true);
    }
    for kind in table.logical_ops {
        apply(&names.kinds("logical_ops", kind)?, &|r| r.logical_op = true);
    }
    for kind in table.transparent {
        apply(&names.kinds("transparent", kind)?, &|r| {
            r.transparent = true
        });
    }
    for kind in table.opaque {
        apply(&names.kinds("opaque", kind)?, &|r| r.opaque = true);
    }

    Ok(Compiled { roles })
}

#[cfg(all(test, feature = "rust"))]
mod tests {
    // Las pruebas usan la gramática de Rust como referencia.
    use super::*;
    use crate::table::*;
    use crate::{Grammar, tables};

    const EMPTY: Table = Table {
        functions: &[],
        structural: &[],
        if_like: &[],
        hybrid: &[],
        jumps: &[],
        logical: &[],
        logical_ops: &[],
        transparent: &[],
        opaque: &[],
    };

    fn rust() -> tree_sitter::Language {
        Grammar::Rust.language().unwrap()
    }

    fn id(language: &tree_sitter::Language, kind: &str) -> u16 {
        let named = language.id_for_node_kind(kind, true);
        if named != 0 {
            named
        } else {
            language.id_for_node_kind(kind, false)
        }
    }

    #[test]
    fn req_10_every_name_and_field_of_the_rust_table_exists_in_its_grammar() {
        let language = rust();
        compile(&language, &tables::rust::TABLE).unwrap();
    }

    #[test]
    fn req_10_an_invented_node_name_fails_naming_the_entry_and_the_section() {
        let table = Table {
            structural: &[StructRule {
                kind: "if_expresion",
                requires_field: None,
            }],
            ..EMPTY
        };
        let error = compile(&rust(), &table).unwrap_err();
        assert_eq!(
            error,
            CompileError::UnknownNode {
                section: "structural",
                name: "if_expresion".into()
            }
        );
        let text = error.to_string();
        assert!(
            text.contains("if_expresion") && text.contains("structural"),
            "{text}"
        );
    }

    #[test]
    fn req_10_an_invented_field_name_fails_naming_the_entry_and_the_section() {
        let table = Table {
            functions: &[FnRule {
                kind: "function_item",
                name: &[NameSource::Field("nombre")],
            }],
            ..EMPTY
        };
        assert_eq!(
            compile(&rust(), &table).unwrap_err(),
            CompileError::UnknownField {
                section: "functions",
                name: "nombre".into()
            }
        );
        let table = Table {
            structural: &[StructRule {
                kind: "if_expression",
                requires_field: Some("nada"),
            }],
            ..EMPTY
        };
        assert_eq!(
            compile(&rust(), &table).unwrap_err(),
            CompileError::UnknownField {
                section: "structural",
                name: "nada".into()
            }
        );
    }

    #[test]
    fn req_10_every_section_validates_its_names() {
        let language = rust();
        let bad = "no_existe";
        let tables = [
            Table {
                functions: &[FnRule {
                    kind: "no_existe",
                    name: &[],
                }],
                ..EMPTY
            },
            Table {
                functions: &[FnRule {
                    kind: "closure_expression",
                    name: &[NameSource::ParentField {
                        parent: "no_existe",
                        field: "pattern",
                    }],
                }],
                ..EMPTY
            },
            Table {
                functions: &[FnRule {
                    kind: "closure_expression",
                    name: &[NameSource::ParentField {
                        parent: "let_declaration",
                        field: "no_existe",
                    }],
                }],
                ..EMPTY
            },
            Table {
                if_like: &["no_existe"],
                ..EMPTY
            },
            Table {
                hybrid: &["no_existe"],
                ..EMPTY
            },
            Table {
                jumps: &[JumpRule {
                    kind: "no_existe",
                    keywords: &[],
                    label: LabelRule::ChildKind("label"),
                }],
                ..EMPTY
            },
            Table {
                jumps: &[JumpRule {
                    kind: "break_expression",
                    keywords: &["no_existe"],
                    label: LabelRule::ChildKind("label"),
                }],
                ..EMPTY
            },
            Table {
                jumps: &[JumpRule {
                    kind: "break_expression",
                    keywords: &[],
                    label: LabelRule::ChildKind("no_existe"),
                }],
                ..EMPTY
            },
            Table {
                jumps: &[JumpRule {
                    kind: "break_expression",
                    keywords: &[],
                    label: LabelRule::Field("no_existe"),
                }],
                ..EMPTY
            },
            Table {
                logical: &["no_existe"],
                ..EMPTY
            },
            Table {
                logical_ops: &["no_existe"],
                ..EMPTY
            },
            Table {
                transparent: &["no_existe"],
                ..EMPTY
            },
            Table {
                opaque: &["no_existe"],
                ..EMPTY
            },
        ];
        for table in tables {
            let error = compile(&language, &table).unwrap_err();
            assert!(error.to_string().contains(bad), "{error}");
        }
    }

    #[test]
    fn req_10_a_kind_repeated_in_a_single_valued_section_is_an_error() {
        let table = Table {
            structural: &[
                StructRule {
                    kind: "if_expression",
                    requires_field: None,
                },
                StructRule {
                    kind: "if_expression",
                    requires_field: None,
                },
            ],
            ..EMPTY
        };
        assert_eq!(
            compile(&rust(), &table).unwrap_err(),
            CompileError::Duplicate {
                section: "structural",
                name: "if_expression".into()
            }
        );
        let table = Table {
            functions: &[
                FnRule {
                    kind: "function_item",
                    name: &[],
                },
                FnRule {
                    kind: "function_item",
                    name: &[],
                },
            ],
            ..EMPTY
        };
        assert!(matches!(
            compile(&rust(), &table).unwrap_err(),
            CompileError::Duplicate {
                section: "functions",
                ..
            }
        ));
        const JUMP: JumpRule = JumpRule {
            kind: "break_expression",
            keywords: &[],
            label: LabelRule::ChildKind("label"),
        };
        let table = Table {
            jumps: &[JUMP, JUMP],
            ..EMPTY
        };
        assert!(matches!(
            compile(&rust(), &table).unwrap_err(),
            CompileError::Duplicate {
                section: "jumps",
                ..
            }
        ));
    }

    #[test]
    fn req_10_roles_of_the_rust_table_land_on_the_right_node_kinds() {
        let language = rust();
        let compiled = compile(&language, &tables::rust::TABLE).unwrap();
        let role = |kind: &str| compiled.role(id(&language, kind));

        let if_role = role("if_expression");
        assert!(if_role.structural.is_some() && if_role.if_like);
        assert_eq!(if_role.structural.as_ref().unwrap().requires_field, None);
        assert!(!if_role.hybrid && if_role.function.is_none());

        let else_role = role("else_clause");
        assert!(else_role.hybrid && else_role.structural.is_none());

        let let_role = role("let_declaration");
        let required = let_role.structural.as_ref().unwrap().requires_field;
        assert_eq!(required, language.field_id_for_name("alternative"));
        assert!(required.is_some());

        let function = role("function_item").function.as_ref().unwrap();
        assert_eq!(
            function.names,
            [NameFrom::Field(language.field_id_for_name("name").unwrap())]
        );
        let closure = role("closure_expression").function.as_ref().unwrap();
        assert_eq!(
            closure.names,
            [NameFrom::ParentField {
                parent: vec![id(&language, "let_declaration")],
                field: language.field_id_for_name("pattern").unwrap(),
            }]
        );

        let jump = role("break_expression").jump.as_ref().unwrap();
        assert_eq!(jump.label, Label::Child(vec![id(&language, "label")]));
        assert!(jump.keywords.is_empty());
        assert!(role("continue_expression").jump.is_some());

        assert!(role("binary_expression").logical);
        assert!(role("&&").logical_op && role("||").logical_op && !role("<").logical_op);
        assert!(role("parenthesized_expression").transparent);
        assert!(role("token_tree").opaque);
        assert_eq!(role("identifier"), &Role::default());
    }

    #[test]
    fn req_10_a_name_with_several_visible_ids_is_registered_on_all_of_them() {
        let language = rust();
        // `block` es a la vez un token anónimo y un nodo con nombre; `match_arm`
        // tiene dos nodos con nombre distintos.
        let block = (
            language.id_for_node_kind("block", true),
            language.id_for_node_kind("block", false),
        );
        assert!(block.0 != 0 && block.1 != 0 && block.0 != block.1);
        let arms: Vec<u16> = (0..u16::try_from(language.node_kind_count()).unwrap())
            .filter(|id| language.node_kind_for_id(*id) == Some("match_arm"))
            .collect();
        assert!(arms.len() >= 2, "{arms:?}");

        let table = Table {
            opaque: &["block", "match_arm"],
            ..EMPTY
        };
        let compiled = compile(&language, &table).unwrap();
        for id in [block.0, block.1].into_iter().chain(arms) {
            assert!(compiled.role(id).opaque, "{id}");
        }
    }

    #[test]
    fn req_10_hidden_nodes_do_not_count_as_existing() {
        let table = Table {
            opaque: &["_expression"],
            ..EMPTY
        };
        assert!(matches!(
            compile(&rust(), &table).unwrap_err(),
            CompileError::UnknownNode { .. }
        ));
    }

    #[test]
    fn req_10_an_id_outside_the_grammar_has_the_empty_role() {
        let compiled = compile(&rust(), &tables::rust::TABLE).unwrap();
        assert_eq!(compiled.role(u16::MAX), &Role::default());
    }
}

use debtscope_structure::Grammar;
use tree_sitter::Parser;
fn main() {
    let names = [
        "function_declaration",
        "generator_function_declaration",
        "generator_function",
        "function_expression",
        "function",
        "arrow_function",
        "method_definition",
        "public_field_definition",
        "field_definition",
        "variable_declarator",
        "pair",
        "assignment_expression",
        "augmented_assignment_expression",
        "if_statement",
        "else_clause",
        "ternary_expression",
        "switch_statement",
        "for_statement",
        "for_in_statement",
        "while_statement",
        "do_statement",
        "catch_clause",
        "break_statement",
        "continue_statement",
        "binary_expression",
        "parenthesized_expression",
        "statement_identifier",
        "labeled_statement",
        "&&",
        "||",
        "??",
        "jsx_element",
        "template_substitution",
    ];
    let fields = [
        "name",
        "key",
        "left",
        "property",
        "label",
        "value",
        "operator",
        "alternative",
    ];
    for g in [Grammar::TypeScript, Grammar::Tsx, Grammar::JavaScript] {
        let l = g.language().unwrap();
        let missing: Vec<_> = names
            .iter()
            .filter(|n| l.id_for_node_kind(n, true) == 0 && l.id_for_node_kind(n, false) == 0)
            .collect();
        let nofield: Vec<_> = fields
            .iter()
            .filter(|f| l.field_id_for_name(f).is_none())
            .collect();
        println!("{g:?} nodos ausentes: {missing:?} campos ausentes: {nofield:?}");
    }
    let sample = std::env::args().nth(1).unwrap();
    let which = std::env::args().nth(2).unwrap();
    let g = match which.as_str() {
        "ts" => Grammar::TypeScript,
        "tsx" => Grammar::Tsx,
        _ => Grammar::JavaScript,
    };
    let mut p = Parser::new();
    p.set_language(&g.language().unwrap()).unwrap();
    let t = p.parse(&sample, None).unwrap();
    println!(
        "error={} {}",
        t.root_node().has_error(),
        t.root_node().to_sexp()
    );
}

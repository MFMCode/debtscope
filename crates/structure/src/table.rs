//! Formato de las tablas: qué hace cada nodo de una gramática en el cálculo.
//!
//! Todo son nombres de nodo y de campo, nunca código. `compile` comprueba que
//! existen en la gramática, de modo que una actualización que los renombre
//! falle en lugar de puntuar mal.

/// Descripción completa de un lenguaje.
#[derive(Debug, Clone, Copy)]
pub struct Table {
    /// Nodos que son una función o un cierre.
    pub functions: &'static [FnRule],
    /// Estructuras que suman `1 + nivel` y suben el nivel.
    pub structural: &'static [StructRule],
    /// Estructurales que admiten `else` y `else if`.
    pub if_like: &'static [&'static str],
    /// Ramas `else if` y `else`: suman 1 sin nivel, y su cuerpo sube el nivel.
    pub hybrid: &'static [&'static str],
    /// Saltos que suman 1 solo si llevan etiqueta.
    pub jumps: &'static [JumpRule],
    /// Nodos binarios que pueden ser un operador lógico.
    pub logical: &'static [&'static str],
    /// Los operadores lógicos, como nodos anónimos (`&&`, `and`).
    pub logical_ops: &'static [&'static str],
    /// Nodos que no cortan una secuencia lógica (paréntesis).
    pub transparent: &'static [&'static str],
    /// Nodos cuyo contenido no se recorre.
    pub opaque: &'static [&'static str],
}

/// Una función y de dónde sale su nombre.
#[derive(Debug, Clone, Copy)]
pub struct FnRule {
    pub kind: &'static str,
    /// Se prueban en orden; sin ninguna coincidencia, la unidad es anónima.
    pub name: &'static [NameSource],
}

#[derive(Debug, Clone, Copy)]
pub enum NameSource {
    /// Un campo de la propia función.
    Field(&'static str),
    /// Un campo del padre, si el padre es de ese tipo (`let f = |x| …`).
    ParentField {
        parent: &'static str,
        field: &'static str,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct StructRule {
    pub kind: &'static str,
    /// Solo cuenta si el nodo tiene este campo (el `else` de `let … else`).
    pub requires_field: Option<&'static str>,
}

/// Un salto (`break`, `continue`) que solo suma si lleva etiqueta.
#[derive(Debug, Clone, Copy)]
pub struct JumpRule {
    pub kind: &'static str,
    /// Palabras con las que debe empezar el nodo; vacío, cualquiera. Sirve
    /// cuando varios saltos comparten nodo (`return x` y `break x`).
    pub keywords: &'static [&'static str],
    pub label: LabelRule,
}

#[derive(Debug, Clone, Copy)]
pub enum LabelRule {
    /// La etiqueta está en este campo.
    Field(&'static str),
    /// La etiqueta es un hijo de este tipo.
    ChildKind(&'static str),
}

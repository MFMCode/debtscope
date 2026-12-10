// expect: total=1 functions=1 partial=true m=1
// rules: structural
// Caso conocido: la gramática marca como error una clase con todo el cuerpo en una línea
// (`MISSING _class_member_semi`), pero la estructura y el valor son correctos.
class K { fun m(c: Boolean) { if (c) { } } }

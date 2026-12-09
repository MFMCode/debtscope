// line comment
/* block
   comment */
const a = 1; // trailing
const s = "/* not a block";
const t = '// not a comment';
const tpl = `template // not a comment
/* still template */
end`;
const u = 2;

/* marker: TODO */
export function f(): number {
  return a + u;
}

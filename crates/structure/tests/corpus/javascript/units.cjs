// expect: total=4 functions=4 a=1 f=1 #p=1 module.exports=1
// rules: structural
class S {
  a(c) { if (c) { } }                               // +1
  static f = (c) => { if (c) { } };                 // unidad llamada f: +1
  #p = function (c) { if (c) { } };                 // unidad llamada #p: +1
}
module.exports = function (c) { if (c) { } };       // unidad llamada module.exports: +1

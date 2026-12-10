// expect: total=4 functions=1 sequence=4
// rules: structural
function sequence(a: boolean, xs: number[]): void {
  if (a) { }                                          // +1
  for (const x of xs) { }                             // +1
  while (a) { }                                       // +1
  switch (a) { case true: break; default: break; }    // +1
}

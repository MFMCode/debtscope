# expect: total=26 functions=10 all_and=2 all_or=2 mixed_or=4 mixed_long=4 negated=3 grouped_same=2 grouped_other=3 outside=3 cut_by_sum=3
# rules: fundamental sequences
def all_and(a, b, c, d):
    if a and b and c and d: pass
def all_or(a, b, c, d):
    if a or b or c or d: pass
def mixed_or(a, b, c, d):
    if a or b and c or d: pass
def mixed_long(a, b, c, d, e, f):
    if a and b and c or d or e and f: pass
def negated(a, b, c):
    if a and not (b and c): pass
def grouped_same(a, b, c):
    if a and (b and c): pass
def grouped_other(a, b, c):
    if a and (b or c): pass
# Una suma corta la secuencia: lo de dentro del paréntesis es otra.
def cut_by_sum(a, b, c, d):
    if a > 0 and b + (c > 0 and d > 0): pass
def outside(a, b):
    x = a and b                 # +1
    call(a or b)                # +1
    return x and b              # +1
def call(v):
    pass

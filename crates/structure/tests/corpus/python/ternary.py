# expect: total=7 functions=3 plain=1 in_if=3 chained=3
# rules: structural nesting
def plain(a, b, c):
    x = b if a else c                   # +1
    return x

def in_if(p, a, b, c):
    if p:                               # +1
        x = b if a else c               # +1 +1
        return x

def chained(a, b, c, d, e):
    return b if a else d if c else e    # +1 y la segunda +1 +1

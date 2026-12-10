# expect: total=23 functions=6 chain=3 in_else=4 mixed=5 ladder=4 in_loop=4 cond_elif=3
# rules: hybrid nesting
def chain(a, b):
    if a:                       # +1
        pass
    elif b:                     # +1
        pass
    else:                       # +1
        pass

def in_else(a, b):
    if a:                       # +1
        pass
    else:                       # +1
        if b:                   # +1 +1
            pass

def mixed(a, b, c):
    if a:                       # +1
        pass
    elif b:                     # +1
        if c:                   # +2
            pass
    else:                       # +1
        pass

def ladder(a, b, c):
    if a:                       # +1
        pass
    elif b:                     # +1
        pass
    elif c:                     # +1
        pass
    else:                       # +1
        pass

def in_loop(xs, a):
    for x in xs:                # +1
        if a:                   # +2
            pass
        else:                   # +1
            pass

def cond_elif(a, b, c):
    if a:                       # +1
        pass
    elif b and c:               # +1 y la secuencia +1
        pass

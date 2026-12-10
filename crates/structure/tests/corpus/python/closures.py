# expect: total=10 functions=5 plain=2 in_if=4 in_lambda=2 pure=0 chained=2
# rules: nested_functions nesting no_count
def plain(c):
    def r():                    # sube el nivel
        if c:                   # +1 +1
            pass

def in_if(c):
    if c:                       # +1
        def r():                # sube el nivel
            if c:               # +1 +2
                pass

def in_lambda(xs):
    return lambda x: 1 if x else 0      # la lambda sube el nivel: +1 +1

def pure(xs):
    return list(map(lambda x: x * 2, xs))

def chained(c):
    def f(x):
        if x:                   # +1 +1
            pass
    g = lambda x: x + 1         # 0
    return g

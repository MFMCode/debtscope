# expect: total=6 functions=2 outer=4 o2=2
# rules: nesting nested_functions
def outer(a):
    if a:                       # +1
        def inner(c):           # sube el nivel
            if c:               # +1 +2
                pass

def o2():
    def inner(c):
        if c:                   # +1 +1
            pass

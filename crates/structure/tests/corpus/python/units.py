# expect: total=6 functions=4 a=1 b=3 free=1 decorated=1
# rules: structural
class S:
    def a(self, c):
        if c:                           # +1
            pass

    def b(self, c):
        if c:                           # +1
            if c:                       # +2
                pass

def free(c):
    if c:                               # +1
        pass

@decorator
def decorated(c):
    if c:                               # +1, el decorador no suma ni es una unidad
        pass

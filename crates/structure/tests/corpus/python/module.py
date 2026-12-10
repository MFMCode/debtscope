# expect: total=3 functions=2 f=1 g=1 <module>=1
# rules: structural
if True:                        # unidad <module>: +1
    pass

def f(c):
    if c:                       # +1
        pass

g = lambda x: 1 if x else 0     # una lambda de nivel superior es una unidad llamada g

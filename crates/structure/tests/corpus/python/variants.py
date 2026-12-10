# expect: total=4 functions=1 f=4
# rules: structural no_count
def f(xs, a, b):
    for x in xs:            # +1
        pass
    else:                   # 0
        pass
    try:                    # 0
        pass
    except (A, B):          # +1 (un solo except aunque capture varios tipos)
        pass
    except C:               # +1
        pass
    else:                   # 0
        pass
    finally:                # 0
        pass
    ys = [x for x in xs if x]   # 0
    z = a if b else 0           # +1

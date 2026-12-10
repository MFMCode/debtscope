# expect: total=9 functions=1 nested=9
# rules: structural nesting
def nested(c1, c2):
    if c1:                          # +1
        for _ in range(10):         # +2 (nivel 1)
            while c2:               # +3 (nivel 2)
                pass
    try:                            # no suma
        pass
    except Exception:               # +1
        if c2:                      # +2 (nivel 1)
            pass

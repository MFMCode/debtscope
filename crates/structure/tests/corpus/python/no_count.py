# expect: total=3 functions=2 quiet=3
# rules: no_count
async def quiet(xs, n):
    with open("f") as fh:               # no suma
        assert n > 0                    # no suma
    ys = [x for x in xs if x]           # no suma
    zs = (x for x in xs if x)           # no suma
    ds = {k: 1 for k in xs}             # no suma
    await other()                       # no suma
    try:                                # no suma
        pass
    finally:                            # no suma
        pass
    while n:                            # +1
        if n == 1:                      # +2
            continue                    # no suma
        break
    else:                               # el else de un bucle no suma
        pass
    return ys

async def other():
    return 1

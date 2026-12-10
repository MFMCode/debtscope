# expect: total=4 functions=1 sequence=4
# rules: structural
def sequence(a, xs):
    if a:                       # +1
        pass
    for x in xs:                # +1
        pass
    while a:                    # +1
        pass
    match a:                    # +1, una sola vez
        case 1:
            pass
        case _:
            pass

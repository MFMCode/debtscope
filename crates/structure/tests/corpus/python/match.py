# expect: total=1 functions=1 get_words=1
# rules: structural no_count
def get_words(n):
    match n:                    # +1, una sola vez
        case 1:
            return "one"
        case 2:
            return "two"
        case 3:
            return "three"
        case _:
            return "other"

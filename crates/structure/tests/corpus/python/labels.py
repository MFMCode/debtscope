# expect: total=6 functions=1 sum_of_primes=6
# rules: nesting no_count
def sum_of_primes(max):
    total = 0
    for i in range(1, max + 1):         # +1
        for j in range(2, i):           # +2
            if i % j == 0:              # +3
                continue                # Python no tiene etiquetas: no suma
        total += i
    return total

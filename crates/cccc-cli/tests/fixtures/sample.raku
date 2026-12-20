# Fixture with known complexity values, used by integration tests.

# Cognitive: for(+1) + nested for(+2) + nested `if` modifier(+3) + labelled next(+1) = 7
# Cyclomatic: base 1 + for + for + if = 4
sub sum-of-primes($max) {
    my $total = 0;
    OUTER: for 2..$max -> $i {
        for 2..^$i -> $j {
            next OUTER if $i %% $j;
        }
        $total += $i;
    }
    return $total;
}

# Cognitive: given(+1) = 1 ; Cyclomatic: base 1 + 2 `when` arms = 3
sub get-words($number) {
    given $number {
        when 1 { "one" }
        when 2 { "a couple" }
        default { "lots" }
    }
}

# Cognitive: if(+1) + &&(+1) = 2 ; Cyclomatic: base 1 + if + && = 3
sub classify($a, $b) {
    if $a && $b {
        return "both";
    }
    return "not";
}

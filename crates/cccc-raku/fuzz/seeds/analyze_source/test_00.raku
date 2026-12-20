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

sub get-words($number) {
    given $number {
        when 1 { "one" }
        when 2 { "a couple" }
        default { "lots" }
    }
}

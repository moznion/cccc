sub f($x, $y) { with $y { .say } orwith $x { 1 } else { 2 }; say 1 without $y }

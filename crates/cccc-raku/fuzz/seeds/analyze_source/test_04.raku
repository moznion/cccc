sub f($x, $y) { my $z = $x && $y && $x || $y; my $d = $x // 0; my $a = $x andthen $y orelse 5 }

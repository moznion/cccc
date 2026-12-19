class Foo {\n  method bar($k) { $k > 1 ?? self.bar($k - 1) !! 0 }\n  multi method baz(Int $i) { samewith($i.Str) }\n}

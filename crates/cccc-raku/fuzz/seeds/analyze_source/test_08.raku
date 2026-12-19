sub f(@a) { @a.map: -> $v { $v > 1 ?? $v !! 0 } }

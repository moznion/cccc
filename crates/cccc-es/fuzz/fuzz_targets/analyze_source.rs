//! Feeds arbitrary input through the whole ECMAScript/TypeScript pipeline
//! (parser, IR lowering, scoring). The only property checked is that it
//! returns: no panic, no stack overflow, no hang.
#![no_main]

use std::path::Path;

use libfuzzer_sys::fuzz_target;

/// The adapter parses differently by extension; the first input byte picks
/// one, the rest is the source.
const EXTS: &[&str] = &["ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs"];

/// Most re-parse points an input may hold. oxc_parser parses the rest of the
/// input again after a wrong guess at each of these, so its time grows
/// exponentially with their number:
///
/// * `<` in TypeScript mode, guessed to open type arguments: ~3x per `<`
///   (oxc-project/oxc#27637).
/// * `async` in any mode, when the `(` list after it mentions `await`: ~2x per
///   `async` (oxc-project/oxc#31200).
///
/// The two multiply when nested in each other, so they share one cap. Without
/// it the fuzzer finds those upstream hangs and stops there. Stop counting each
/// one once oxc ships its fix.
const MAX_REPARSE_POINTS: usize = 10;

fuzz_target!(|data: &[u8]| {
    let Some((&pick, rest)) = data.split_first() else {
        return;
    };
    // The CLI reads files with `read_to_string`, so non-UTF-8 input never
    // reaches the adapter.
    let Ok(source) = std::str::from_utf8(rest) else {
        return;
    };
    let ext = EXTS[pick as usize % EXTS.len()];
    let is_ts = matches!(ext, "ts" | "tsx" | "mts" | "cts");
    let mut reparse_points = source.matches("async").count();
    if is_ts {
        reparse_points += source.matches('<').count();
    }
    if reparse_points > MAX_REPARSE_POINTS {
        return;
    }
    let path = format!("fuzz.{ext}");
    let _ = cccc_es::analyze_source(Path::new(&path), source);
});

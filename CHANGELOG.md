# Changelog

## [v1.13.0](https://github.com/moznion/cccc/compare/v1.12.0...v1.13.0) - 2027-01-02

- fix(wasm): arm the Raku stack guard from the measured stack by @moznion in https://github.com/moznion/cccc/pull/305
- ci(wasm): run the Raku tests and check deep nesting on wasm32-wasip1 by @moznion in https://github.com/moznion/cccc/pull/307
- docs(readme): say what the wasm build does not read and how deep it nests by @moznion in https://github.com/moznion/cccc/pull/308
- docs: bring the documentation in line with what cccc does by @moznion in https://github.com/moznion/cccc/pull/309
- fix(lisp): do not count handler-case's `:no-error` clause as a handler by @moznion in https://github.com/moznion/cccc/pull/311
- fix(vb): do not take optional clauses from the next line by @moznion in https://github.com/moznion/cccc/pull/312
- feat(cli): add --no-violations to turn off the config's violations by @moznion in https://github.com/moznion/cccc/pull/313
- ci: shorten the wasm and fuzz jobs by @moznion in https://github.com/moznion/cccc/pull/315
- build(deps): bump taiki-e/install-action from 2.91.10 to 2.91.12 by @dependabot[bot] in https://github.com/moznion/cccc/pull/317
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/318
- build(deps): bump syn from 3.0.10 to 3.0.12 by @dependabot[bot] in https://github.com/moznion/cccc/pull/320
- build(deps): bump proc-macro2 from 1.0.112 to 1.0.113 by @dependabot[bot] in https://github.com/moznion/cccc/pull/319
- build(deps): bump tree-sitter-swift from 0.7.4 to 0.7.6 by @dependabot[bot] in https://github.com/moznion/cccc/pull/321
- fix(cache): do not reuse a relative path's scores in another directory by @moznion in https://github.com/moznion/cccc/pull/314
- build(wasm): compress the relocations of the module by @moznion in https://github.com/moznion/cccc/pull/316
- ci: fix the wasm build race and the updates of pinned tools by @moznion in https://github.com/moznion/cccc/pull/322
- feat(cli): end the help with examples and exit codes by @moznion in https://github.com/moznion/cccc/pull/323
- docs: add AGENTS.md for working on this repository by @moznion in https://github.com/moznion/cccc/pull/324
- feat(skill): distribute an agent skill for cccc by @moznion in https://github.com/moznion/cccc/pull/310
- build(deps): bump taiki-e/install-action from 2.91.12 to 2.91.13 by @dependabot[bot] in https://github.com/moznion/cccc/pull/326
- build(deps): bump tree-sitter-bats from 0.2.0 to 0.2.1 by @dependabot[bot] in https://github.com/moznion/cccc/pull/327
- docs: correct and clarify the documentation by @moznion in https://github.com/moznion/cccc/pull/328

## [v1.12.0](https://github.com/moznion/cccc/compare/v1.11.1...v1.12.0) - 2026-12-30

- build(deps): bump Swatinem/rust-cache from 770a4141d216c808f6a0edd5ce7e70f2a7731e2f to 40880b8e0c0c94957362ab1608d2c2b424e2f026 by @dependabot[bot] in https://github.com/moznion/cccc/pull/287
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/289
- build(deps): bump ts-parser-perl from 2.1.3 to 2.1.4 by @dependabot[bot] in https://github.com/moznion/cccc/pull/290
- build(deps): bump tree-sitter-python-orchard from 0.6.1 to 0.6.2 by @dependabot[bot] in https://github.com/moznion/cccc/pull/291
- build(deps): bump tree-sitter from 0.27.2 to 0.27.3 by @dependabot[bot] in https://github.com/moznion/cccc/pull/292
- build(deps): bump proc-macro2 from 1.0.107 to 1.0.109 by @dependabot[bot] in https://github.com/moznion/cccc/pull/293
- build(deps): bump taiki-e/install-action from 2.91.4 to 2.91.10 by @dependabot[bot] in https://github.com/moznion/cccc/pull/288
- feat: build and run cccc as WebAssembly (wasm32-wasip1) by @moznion in https://github.com/moznion/cccc/pull/294
- build(deps): update Swatinem/rust-cache requirement to 40880b8e0c0c94957362ab1608d2c2b424e2f026 by @dependabot[bot] in https://github.com/moznion/cccc/pull/297
- build(deps): bump taiki-e/install-action from 2.91.4 to 2.91.10 by @dependabot[bot] in https://github.com/moznion/cccc/pull/296
- build(deps): bump taiki-e/upload-rust-binary-action from 65ac4638d8fc11a4a41e95fa01280518c70ceb78 to 9c415d4c67bf4e6c1b9887d871740f1a1414200d by @dependabot[bot] in https://github.com/moznion/cccc/pull/298
- build(deps): bump proc-macro2 from 1.0.109 to 1.0.112 by @dependabot[bot] in https://github.com/moznion/cccc/pull/299
- build(deps): bump gosyn from 0.2.16 to 0.3.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/300
- build(deps): bump serde_json from 1.0.154 to 1.0.157 by @dependabot[bot] in https://github.com/moznion/cccc/pull/301
- build(deps): bump toml from 1.2.2+spec-1.1.0 to 1.2.3+spec-1.1.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/302
- build: revert the workspace version to 1.11.1 by @moznion in https://github.com/moznion/cccc/pull/304

## [v1.11.1](https://github.com/moznion/cccc/compare/v1.11.0...v1.11.1) - 2026-12-27

- feat(raku): publish cccc-raku to crates.io and enable Raku by default by @moznion in https://github.com/moznion/cccc/pull/285

## [v1.11.0](https://github.com/moznion/cccc/compare/v1.10.3...v1.11.0) - 2026-12-27

### New Language Support: Raku

- feat: Raku support via mutsu-syntax by @kfly8 in https://github.com/moznion/cccc/pull/266
- fix(raku): score the `when` arms of any block as one switch by @moznion in https://github.com/moznion/cccc/pull/280
- fix(raku): score code in `token`, `rule` and `regex` declarations by @moznion in https://github.com/moznion/cccc/pull/281
- docs(raku): describe how `use lib` affects the result by @moznion in https://github.com/moznion/cccc/pull/282

### Behavioral (Score) Changes

- build(cs): switch the C# grammar back to the official tree-sitter-c-sharp 0.25 by @moznion in https://github.com/moznion/cccc/pull/249
  - This change switches the C# analyzer library, which may affect the resulting scores.

### Maintenance

- build(deps): bump taiki-e/install-action from 2.90.14 to 2.91.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/260
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/261
- build(deps): bump ts-parser-perl from 2.1.2 to 2.1.3 by @dependabot[bot] in https://github.com/moznion/cccc/pull/262
- build(deps): bump ignore from 0.4.33 to 0.4.35 by @dependabot[bot] in https://github.com/moznion/cccc/pull/263
- build(deps): bump clap from 4.6.7 to 4.6.10 by @dependabot[bot] in https://github.com/moznion/cccc/pull/264
- build(deps): bump taiki-e/install-action from 2.91.0 to 2.91.4 by @dependabot[bot] in https://github.com/moznion/cccc/pull/269
- build(deps): bump ruby-prism from 2.1.0 to 2.3.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/274
- build(deps): bump Songmu/tagpr from 1.22.0 to 1.22.1 by @dependabot[bot] in https://github.com/moznion/cccc/pull/271
- build(deps): bump taiki-e/upload-rust-binary-action from a579b5a30da00a08463241be009664333f1150df to 65ac4638d8fc11a4a41e95fa01280518c70ceb78 by @dependabot[bot] in https://github.com/moznion/cccc/pull/272
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/273
- build(deps): bump tree-sitter-scala from 0.26.14 to 0.26.15 by @dependabot[bot] in https://github.com/moznion/cccc/pull/277
- build(deps): bump Swatinem/rust-cache from eedcf2fb1c22f010a0eb66b92f378c110977f266 to 770a4141d216c808f6a0edd5ce7e70f2a7731e2f by @dependabot[bot] in https://github.com/moznion/cccc/pull/270
- build(deps): bump serde from 1.0.229 to 1.0.230 by @dependabot[bot] in https://github.com/moznion/cccc/pull/275
- build: raise the minimum Rust version to 1.101 by @moznion in https://github.com/moznion/cccc/pull/279
- test(es): skip fuzz inputs with many `async` until oxc fixes its hang by @moznion in https://github.com/moznion/cccc/pull/284
- fix(sh): avoid an out-of-bounds read in the Bats scanner by @moznion in https://github.com/moznion/cccc/pull/283

## [v1.10.3](https://github.com/moznion/cccc/compare/v1.10.2...v1.10.3) - 2026-12-10

- build(deps): bump taiki-e/install-action from 2.90.11 to 2.90.14 by @dependabot[bot] in https://github.com/moznion/cccc/pull/251
- build(deps): bump taiki-e/upload-rust-binary-action from 6a121d0da97db8dea9d4a7eb71116bd508c170c7 to a579b5a30da00a08463241be009664333f1150df by @dependabot[bot] in https://github.com/moznion/cccc/pull/252
- build(deps): bump the php-parser group with 2 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/254
- build(deps): bump ts-parser-perl from 2.0.4 to 2.1.2 by @dependabot[bot] in https://github.com/moznion/cccc/pull/255
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/253
- fix(vb): avoid cubic sub-list cache lookups in nested units by @moznion in https://github.com/moznion/cccc/pull/258

## [v1.10.2](https://github.com/moznion/cccc/compare/v1.10.1...v1.10.2) - 2026-12-01

- build(deps): bump taiki-e/install-action from 2.90.7 to 2.90.11 by @dependabot[bot] in https://github.com/moznion/cccc/pull/241
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/242
- build(deps): bump gosyn from 0.2.15 to 0.2.16 by @dependabot[bot] in https://github.com/moznion/cccc/pull/244
- build(deps): bump tree-sitter-scala from 0.26.13 to 0.26.14 by @dependabot[bot] in https://github.com/moznion/cccc/pull/245
- build(deps): bump rust-toolchain from 1.100.0 to 1.100.1 by @dependabot[bot] in https://github.com/moznion/cccc/pull/246
- build(deps): bump tree-sitter-java-orchard from 0.5.22 to 0.5.25 by @dependabot[bot] in https://github.com/moznion/cccc/pull/247

## [v1.10.1](https://github.com/moznion/cccc/compare/v1.10.0...v1.10.1) - 2026-11-25

- build(deps): bump taiki-e/install-action from 2.90.4 to 2.90.7 by @dependabot[bot] in https://github.com/moznion/cccc/pull/232
- build(deps): bump taiki-e/upload-rust-binary-action from 635c9808bd4cc93075dc35fde34fee68a5945670 to 6a121d0da97db8dea9d4a7eb71116bd508c170c7 by @dependabot[bot] in https://github.com/moznion/cccc/pull/233
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/234
- build(deps): bump tree-sitter-scala from 0.26.3 to 0.26.13 by @dependabot[bot] in https://github.com/moznion/cccc/pull/235
- build(deps): bump toml from 1.2.1+spec-1.1.0 to 1.2.2+spec-1.1.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/237
- build(deps): bump zigsyn from 0.1.0 to 0.2.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/238

## [v1.10.0](https://github.com/moznion/cccc/compare/v1.9.2...v1.10.0) - 2026-11-22

- fix(cli): omit files with no remaining functions in --table --min output by @moznion in https://github.com/moznion/cccc/pull/229
- feat: shell adapter for Bash / POSIX sh / Bats (cccc-sh) by @moznion in https://github.com/moznion/cccc/pull/228
- feat(cli): add --format simple and --violations; deprecate --table by @moznion in https://github.com/moznion/cccc/pull/230

## [v1.9.2](https://github.com/moznion/cccc/compare/v1.9.1...v1.9.2) - 2026-11-18

- build(deps): bump Swatinem/rust-cache from c8037a86dde8214a8310e9f54a8fc61ab362aa31 to eedcf2fb1c22f010a0eb66b92f378c110977f266 by @dependabot[bot] in https://github.com/moznion/cccc/pull/217
- build(deps): bump taiki-e/install-action from 2.90.2 to 2.90.4 by @dependabot[bot] in https://github.com/moznion/cccc/pull/218
- build(deps): bump rust-toolchain from 1.99.1 to 1.100.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/219
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/220
- build(deps): bump the php-parser group with 2 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/221
- build(deps): bump tree-sitter-python-orchard from 0.6.0 to 0.6.1 by @dependabot[bot] in https://github.com/moznion/cccc/pull/222
- build(deps): bump tree-sitter from 0.27.1 to 0.27.2 by @dependabot[bot] in https://github.com/moznion/cccc/pull/223

## [v1.9.1](https://github.com/moznion/cccc/compare/v1.9.0...v1.9.1) - 2026-11-11

- build(deps): bump taiki-e/install-action from 2.88.1 to 2.90.2 by @dependabot[bot] in https://github.com/moznion/cccc/pull/208
- build(deps): bump Songmu/tagpr from 1.21.4 to 1.22.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/209
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/210
- build(deps): bump globset from 0.4.20 to 0.4.21 by @dependabot[bot] in https://github.com/moznion/cccc/pull/211
- build(deps): bump toml from 1.1.8+spec-1.1.0 to 1.2.1+spec-1.1.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/212
- build(deps): bump ts-parser-perl from 2.0.0 to 2.0.4 by @dependabot[bot] in https://github.com/moznion/cccc/pull/213
- fix(zig): refuse input zigsyn would duplicate exponentially by @moznion in https://github.com/moznion/cccc/pull/216

## [v1.9.0](https://github.com/moznion/cccc/compare/v1.8.6...v1.9.0) - 2026-11-10

- Support Dart 3.12 and 3.13 syntax in cccc-dart by @ikesyo in https://github.com/moznion/cccc/pull/204

## [v1.8.6](https://github.com/moznion/cccc/compare/v1.8.5...v1.8.6) - 2026-11-03

- fix(py): switch to tree-sitter-python-orchard for PEP 798 support by @moznion in https://github.com/moznion/cccc/pull/194
- build(deps): bump taiki-e/upload-rust-binary-action from c9fd34ac3f25588d61a93f54c84c0aa13b5af439 to 635c9808bd4cc93075dc35fde34fee68a5945670 by @dependabot[bot] in https://github.com/moznion/cccc/pull/195
- build(deps): bump taiki-e/install-action from 2.87.31 to 2.88.1 by @dependabot[bot] in https://github.com/moznion/cccc/pull/196
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/197
- build(deps): bump ruby-prism from 2.0.0 to 2.1.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/200
- build(deps): bump the php-parser group with 2 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/198
- build(deps): bump tree-sitter-dart from 0.2.0 to 0.3.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/199

## [v1.8.5](https://github.com/moznion/cccc/compare/v1.8.4...v1.8.5) - 2026-10-28

- ci(fuzz): fix corpus push retry failing on missing git identity by @moznion in https://github.com/moznion/cccc/pull/181
- ci(fuzz): persist the corpus from a single aggregate job by @moznion in https://github.com/moznion/cccc/pull/183
- build(deps): bump Swatinem/rust-cache from f0d9c3887740aee45f6153b24b3a6b815192ec16 to c8037a86dde8214a8310e9f54a8fc61ab362aa31 by @dependabot[bot] in https://github.com/moznion/cccc/pull/185
- build(deps): bump Songmu/tagpr from 1.21.3 to 1.21.4 by @dependabot[bot] in https://github.com/moznion/cccc/pull/186
- build(deps): bump tree-sitter-scala from 0.26.2 to 0.26.3 by @dependabot[bot] in https://github.com/moznion/cccc/pull/190
- build(deps): bump taiki-e/install-action from 2.87.29 to 2.87.31 by @dependabot[bot] in https://github.com/moznion/cccc/pull/187
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/188
- build(deps): bump php-rs-parser and php-ast to 0.26 by @dependabot[bot] in https://github.com/moznion/cccc/pull/189
- build(deps): bump ruby-prism from 1.9.0 to 2.0.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/191

## [v1.8.4](https://github.com/moznion/cccc/compare/v1.8.3...v1.8.4) - 2026-10-21

- build(deps): bump moznion/cccc-action from 1.1.1 to 1.1.2 by @dependabot[bot] in https://github.com/moznion/cccc/pull/170
- build(deps): bump Songmu/tagpr from 1.21.2 to 1.21.3 by @dependabot[bot] in https://github.com/moznion/cccc/pull/171
- build(deps): bump taiki-e/install-action from 2.87.27 to 2.87.29 by @dependabot[bot] in https://github.com/moznion/cccc/pull/172
- build(deps): bump rust-toolchain from 1.99.0 to 1.99.1 by @dependabot[bot] in https://github.com/moznion/cccc/pull/173
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/174
- build(deps): bump syn from 3.0.8 to 3.0.9 by @dependabot[bot] in https://github.com/moznion/cccc/pull/175
- build(deps): bump serde_json from 1.0.151 to 1.0.154 by @dependabot[bot] in https://github.com/moznion/cccc/pull/177
- fix(vb): avoid exponential re-parsing of nested interpolation holes by @moznion in https://github.com/moznion/cccc/pull/180
- test: add cargo-fuzz targets for every language adapter by @moznion in https://github.com/moznion/cccc/pull/158

## [v1.8.3](https://github.com/moznion/cccc/compare/v1.8.2...v1.8.3) - 2026-10-16

- build(deps): bump taiki-e/install-action from 2.87.23 to 2.87.27 by @dependabot[bot] in https://github.com/moznion/cccc/pull/161
- build(deps): bump taiki-e/upload-rust-binary-action from 83da96bda7236fccb55e1886b220e1115df5f1a8 to c9fd34ac3f25588d61a93f54c84c0aa13b5af439 by @dependabot[bot] in https://github.com/moznion/cccc/pull/162
- build(deps): bump Songmu/tagpr from 1.21.1 to 1.21.2 by @dependabot[bot] in https://github.com/moznion/cccc/pull/163
- build(deps): bump toml from 1.1.6+spec-1.1.0 to 1.1.8+spec-1.1.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/164
- build(deps): bump tree-sitter from 0.27.0 to 0.27.1 by @dependabot[bot] in https://github.com/moznion/cccc/pull/166
- build(deps): bump syn from 3.0.6 to 3.0.8 by @dependabot[bot] in https://github.com/moznion/cccc/pull/167
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/168

## [v1.8.2](https://github.com/moznion/cccc/compare/v1.8.1...v1.8.2) - 2026-10-13

- fix(ci): send a User-Agent on crates.io Trusted Publishing API calls by @moznion in https://github.com/moznion/cccc/pull/159

## [v1.8.1](https://github.com/moznion/cccc/compare/v1.8.0...v1.8.1) - 2026-10-13

- fix(vb): handle #If directives inside interpolated-string lambdas by @moznion in https://github.com/moznion/cccc/pull/146
- ci: open an issue when a scheduled fuzz run finds a failure by @moznion in https://github.com/moznion/cccc/pull/147
- fix(fuzz): stop ASan false OOM; test directives in unterminated VB holes by @moznion in https://github.com/moznion/cccc/pull/148
- test(swift): cover a guard with `as?` before an `open(..)` call in a switch case by @moznion in https://github.com/moznion/cccc/pull/153
- fix: keep deeply nested input from overflowing the stack by @moznion in https://github.com/moznion/cccc/pull/154
- test(cache): make the git-index test immune to ctime drift by @moznion in https://github.com/moznion/cccc/pull/155
- fix(swift): bump tree-sitter-swift to 0.7.4 to parse `as? T ?? x` by @moznion in https://github.com/moznion/cccc/pull/152
- ci: attest release binaries and publish them as immutable releases by @moznion in https://github.com/moznion/cccc/pull/156
- ci: publish to crates.io via Trusted Publishing instead of a long-lived token by @moznion in https://github.com/moznion/cccc/pull/157

## [v1.8.0](https://github.com/moznion/cccc/compare/v1.7.1...v1.8.0) - 2026-10-08

- feat: C# adapter (cccc-cs) by @moznion in https://github.com/moznion/cccc/pull/143
- feat: Visual Basic .NET adapter (cccc-vb) by @moznion in https://github.com/moznion/cccc/pull/145

## [v1.7.1](https://github.com/moznion/cccc/compare/v1.7.0...v1.7.1) - 2026-10-08

- build(deps): bump taiki-e/install-action from 2.87.17 to 2.87.21 by @dependabot[bot] in https://github.com/moznion/cccc/pull/130
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/131
- build(deps): bump moznion/cccc-action from 1.1.0 to 1.1.1 by @dependabot[bot] in https://github.com/moznion/cccc/pull/133
- build(deps): bump taiki-e/upload-rust-binary-action from 9db2ba52f2d913fae376c843748c9d2c2ac2c9ba to 83da96bda7236fccb55e1886b220e1115df5f1a8 by @dependabot[bot] in https://github.com/moznion/cccc/pull/134
- build(deps): bump taiki-e/install-action from 2.87.21 to 2.87.23 by @dependabot[bot] in https://github.com/moznion/cccc/pull/135
- build(deps): bump Songmu/tagpr from 1.21.0 to 1.21.1 by @dependabot[bot] in https://github.com/moznion/cccc/pull/136
- build(deps): bump rust-toolchain from 1.98.1 to 1.99.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/137
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/138
- build(deps): bump the php-parser group with 2 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/139
- fix(java): switch to tree-sitter-java-orchard to parse annotated varargs by @moznion in https://github.com/moznion/cccc/pull/142

## [v1.7.0](https://github.com/moznion/cccc/compare/v1.6.0...v1.7.0) - 2026-09-24

- build(deps): bump dtolnay/rust-toolchain from fa04a1451ff1842e2626ccb99004d0195b455a88 to 2c7215f132e9ebf062739d9130488b56d53c060c by @dependabot[bot] in https://github.com/moznion/cccc/pull/68
- build(deps): bump moznion/cccc-action from 1.0.0 to 1.1.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/69
- build(deps): bump taiki-e/install-action from 2.83.2 to 2.84.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/70
- build(deps): bump php-ast from 0.18.2 to 0.18.3 by @dependabot[bot] in https://github.com/moznion/cccc/pull/72
- build(deps): bump globset from 0.4.18 to 0.4.19 by @dependabot[bot] in https://github.com/moznion/cccc/pull/73
- build(deps): bump toml from 1.1.2+spec-1.1.0 to 1.1.3+spec-1.1.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/75
- build(deps): bump serde_json from 1.0.150 to 1.0.151 by @dependabot[bot] in https://github.com/moznion/cccc/pull/76
- build(deps): bump syn from 2.0.118 to 3.0.2 by @dependabot[bot] in https://github.com/moznion/cccc/pull/74
- build(deps): bump actions/checkout from 7.0.0 to 7.0.1 by @dependabot[bot] in https://github.com/moznion/cccc/pull/71
- build(deps): bump taiki-e/install-action from 2.84.0 to 2.85.2 by @dependabot[bot] in https://github.com/moznion/cccc/pull/77
- build(deps): bump k1LoW/octocov-action from 1.5.1 to 1.5.2 by @dependabot[bot] in https://github.com/moznion/cccc/pull/78
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/79
- build(deps): bump clap from 4.6.1 to 4.6.4 by @dependabot[bot] in https://github.com/moznion/cccc/pull/80
- build(deps): bump proc-macro2 from 1.0.106 to 1.0.107 by @dependabot[bot] in https://github.com/moznion/cccc/pull/81
- build(deps): bump gosyn from 0.2.13 to 0.2.14 by @dependabot[bot] in https://github.com/moznion/cccc/pull/82
- build(deps): bump taiki-e/upload-rust-binary-action from 9e81141ff6bc3277fe5cb780abf417679057bd40 to 14950759bde99e9dbc62b33fff358f17d1542832 by @dependabot[bot] in https://github.com/moznion/cccc/pull/86
- build(deps): bump taiki-e/install-action from 2.85.2 to 2.85.6 by @dependabot[bot] in https://github.com/moznion/cccc/pull/87
- build(deps): bump toml from 1.1.3+spec-1.1.0 to 1.1.4+spec-1.1.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/88
- build(deps): bump clap from 4.6.4 to 4.6.5 by @dependabot[bot] in https://github.com/moznion/cccc/pull/89
- build(deps): bump syn from 3.0.2 to 3.0.3 by @dependabot[bot] in https://github.com/moznion/cccc/pull/90
- build(deps): bump ignore from 0.4.28 to 0.4.31 by @dependabot[bot] in https://github.com/moznion/cccc/pull/92
- langauge rules as lists by @robamu in https://github.com/moznion/cccc/pull/85
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/97
- Add cpp parser by @robamu in https://github.com/moznion/cccc/pull/84
- build(deps): bump php-ast from 0.18.3 to 0.19.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/91
- build(deps): bump globset from 0.4.19 to 0.4.20 by @dependabot[bot] in https://github.com/moznion/cccc/pull/98
- build(deps): bump clap from 4.6.5 to 4.6.6 by @dependabot[bot] in https://github.com/moznion/cccc/pull/99
- ci(dependabot): group php-rs-parser and php-ast updates by @moznion in https://github.com/moznion/cccc/pull/111
- build(deps): bump taiki-e/install-action from 2.85.6 to 2.87.16 by @dependabot[bot] in https://github.com/moznion/cccc/pull/110
- build(deps): bump dtolnay/rust-toolchain from 2c7215f132e9ebf062739d9130488b56d53c060c to 02cb101ec7c40f2c49e1d9714d64511d8e1b74de by @dependabot[bot] in https://github.com/moznion/cccc/pull/108
- build(deps): bump taiki-e/upload-rust-binary-action from 14950759bde99e9dbc62b33fff358f17d1542832 to 9db2ba52f2d913fae376c843748c9d2c2ac2c9ba by @dependabot[bot] in https://github.com/moznion/cccc/pull/107
- test(cli): fix flaky cache_git_index_validates_unreadable_file by @moznion in https://github.com/moznion/cccc/pull/113
- ci: introduce tagpr for release management by @moznion in https://github.com/moznion/cccc/pull/114
- build(deps): bump taiki-e/install-action from 2.87.16 to 2.87.17 by @dependabot[bot] in https://github.com/moznion/cccc/pull/112
- Name C++ functions returning references, conversion operators, and specializations by @moznion in https://github.com/moznion/cccc/pull/115
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/116
- build(deps): bump ignore from 0.4.31 to 0.4.33 by @dependabot[bot] in https://github.com/moznion/cccc/pull/117
- build(deps): bump toml from 1.1.4+spec-1.1.0 to 1.1.6+spec-1.1.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/118
- build(deps): bump Swatinem/rust-cache from e18b497796c12c097a38f9edb9d0641fb99eee32 to f0d9c3887740aee45f6153b24b3a6b815192ec16 by @dependabot[bot] in https://github.com/moznion/cccc/pull/102
- build(deps): bump gosyn from 0.2.14 to 0.2.15 by @dependabot[bot] in https://github.com/moznion/cccc/pull/120
- feat: Add Scala support via tree-sitter-scala by @exoego in https://github.com/moznion/cccc/pull/93
- build(deps): bump serde from 1.0.228 to 1.0.229 by @dependabot[bot] in https://github.com/moznion/cccc/pull/119
- Pin Rust toolchain to 1.98.1 via rust-toolchain.toml by @moznion in https://github.com/moznion/cccc/pull/122
- scala: don't score a lone tuple-destructuring arm as a decision by @moznion in https://github.com/moznion/cccc/pull/123
- build(deps): bump tree-sitter from 0.26.11 to 0.27.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/125
- build(deps): bump syn from 3.0.3 to 3.0.6 by @dependabot[bot] in https://github.com/moznion/cccc/pull/126
- build(deps): bump clap from 4.6.6 to 4.6.7 by @dependabot[bot] in https://github.com/moznion/cccc/pull/127
- ci: fold the release workflow into tagpr.yml by @moznion in https://github.com/moznion/cccc/pull/128
- build(deps): bump ts-parser-perl from 1.2.1 to 2.0.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/124

## [v1.6.0](https://github.com/moznion/cccc/compare/v1.5.0...v1.6.0) - 2026-07-19

- Parallelize file discovery by @moznion in https://github.com/moznion/cccc/pull/60
- Reduce release binary size with panic=abort and opt-level=s by @moznion in https://github.com/moznion/cccc/pull/61
- Make JSON output compact by default, add --pretty by @moznion in https://github.com/moznion/cccc/pull/62
- Add a results cache (--cache) for unchanged files by @moznion in https://github.com/moznion/cccc/pull/63
- Prune deleted files' entries from the results cache by @moznion in https://github.com/moznion/cccc/pull/64
- Validate cache entries by content and git's index — the cache now works in CI by @moznion in https://github.com/moznion/cccc/pull/66
- Add --print-cache-file for tooling that wires cache persistence by @moznion in https://github.com/moznion/cccc/pull/67

## [v1.5.0](https://github.com/moznion/cccc/compare/v1.4.0...v1.5.0) - 2026-07-14

- Add Dart language support by @ikesyo in https://github.com/moznion/cccc/pull/52
- build(deps): bump taiki-e/install-action from 2.82.10 to 2.83.2 by @dependabot[bot] in https://github.com/moznion/cccc/pull/53
- build(deps): bump actions/checkout from 6.0.3 to 7.0.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/54
- build(deps): bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/55
- build(deps): bump ignore from 0.4.27 to 0.4.28 by @dependabot[bot] in https://github.com/moznion/cccc/pull/56
- build(deps): bump gosyn from 0.2.11 to 0.2.13 by @dependabot[bot] in https://github.com/moznion/cccc/pull/57
- build(deps): bump php-rs-parser from 0.18.1 to 0.18.2 by @dependabot[bot] in https://github.com/moznion/cccc/pull/58
- build(deps): bump tree-sitter from 0.26.10 to 0.26.11 by @dependabot[bot] in https://github.com/moznion/cccc/pull/59

## [v1.4.0](https://github.com/moznion/cccc/compare/v1.3.1...v1.4.0) - 2026-07-12

- Add null guard semantics to the core IR by @ikesyo in https://github.com/moznion/cccc/pull/51

## [v1.3.1](https://github.com/moznion/cccc/compare/v1.2.0...v1.3.1) - 2026-07-11

- feat: Zig adapter (cccc-zig) by @ydah in https://github.com/moznion/cccc/pull/45
- Activate continuous complexity measurement using cccc by @moznion in https://github.com/moznion/cccc/pull/46
- Surface parse errors in the summary and warn on stderr by @moznion in https://github.com/moznion/cccc/pull/48
- Setup the code coverage measurement by @moznion in https://github.com/moznion/cccc/pull/49
- feat: add a C adapter (cccc-c) via the official tree-sitter-c grammar by @moznion in https://github.com/moznion/cccc/pull/50
- feat: Perl adapter (cccc-pl) by @moznion in https://github.com/moznion/cccc/pull/43
- feat: Swift adapter (cccc-swift) by @moznion in https://github.com/moznion/cccc/pull/44
- feat: Java adapter (cccc-java) by @moznion in https://github.com/moznion/cccc/pull/47

## [v1.2.0](https://github.com/moznion/cccc/compare/v1.1.0...v1.2.0) - 2026-07-10

- Add Scheme front-end (cccc-scheme) by @zonuexe in https://github.com/moznion/cccc/pull/30
- feat: Add Kotlin adapter (cccc-kt) by @exoego in https://github.com/moznion/cccc/pull/32
- Reorganize the Lisp-family front-ends into three groups (+ Racket support) by @zonuexe in https://github.com/moznion/cccc/pull/31
- fmt by @moznion in https://github.com/moznion/cccc/pull/41
- Bump php-ast from 0.18.1 to 0.18.2 by @dependabot[bot] in https://github.com/moznion/cccc/pull/40
- Bump toml from 0.8.23 to 1.1.2+spec-1.1.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/39
- Bump ignore from 0.4.26 to 0.4.27 by @dependabot[bot] in https://github.com/moznion/cccc/pull/38
- Bump lispexp from 0.5.0 to 0.7.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/37
- Bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/36
- Bump dtolnay/rust-toolchain from 67ef31d5b988238dd797d409d6f9574278e20537 to fa04a1451ff1842e2626ccb99004d0195b455a88 by @dependabot[bot] in https://github.com/moznion/cccc/pull/35
- Bump taiki-e/upload-rust-binary-action from dd5bbe0528f32a483b749797277ab6ef83a29999 to 9e81141ff6bc3277fe5cb780abf417679057bd40 by @dependabot[bot] in https://github.com/moznion/cccc/pull/34
- Bump taiki-e/install-action from 2.82.7 to 2.82.10 by @dependabot[bot] in https://github.com/moznion/cccc/pull/33
- feat: Python adapter (cccc-py) by @moznion in https://github.com/moznion/cccc/pull/42

## [v1.1.0](https://github.com/moznion/cccc/compare/v1.0.0...v1.1.0) - 2026-07-01

- Add Ruby front-end (cccc-rb) by @zonuexe in https://github.com/moznion/cccc/pull/26
- :pencil: doc by @moznion in https://github.com/moznion/cccc/pull/27
- Use zig v0.16.0 for build by @moznion in https://github.com/moznion/cccc/pull/29

## [v1.0.0](https://github.com/moznion/cccc/compare/v0.4.0...v1.0.0) - 2026-07-01

- Bump actions/checkout from 6.0.2 to 7.0.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/22
- Bump dtolnay/rust-toolchain from 3c5f7ea28cd621ae0bf5283f0e981fb97b8a7af9 to 67ef31d5b988238dd797d409d6f9574278e20537 by @dependabot[bot] in https://github.com/moznion/cccc/pull/23
- Bump the oxc group with 6 updates by @dependabot[bot] in https://github.com/moznion/cccc/pull/24
- Unify the CLI commands for each language into a single command by @moznion in https://github.com/moznion/cccc/pull/25

## [v0.4.0](https://github.com/moznion/cccc/compare/v0.3.0...v0.4.0) - 2026-06-27

- Bump ignore from 0.4.25 to 0.4.26 by @dependabot[bot] in https://github.com/moznion/cccc/pull/12
- Bump oxc_ast from 0.135.0 to 0.136.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/9
- Add PHP front-end (cccc-php / cccc-php-cli) by @uzulla in https://github.com/moznion/cccc/pull/19
- Bump syn from 2.0.117 to 2.0.118 by @dependabot[bot] in https://github.com/moznion/cccc/pull/17
- Bump oxc_ast from 0.136.0 to 0.137.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/18
- Bump gosyn from 0.2.10 to 0.2.11 by @dependabot[bot] in https://github.com/moznion/cccc/pull/20
- Support cccc-php release by GitHub Action by @moznion in https://github.com/moznion/cccc/pull/21

## [v0.3.0](https://github.com/moznion/cccc/compare/v0.2.0...v0.3.0) - 2026-06-10

- Bump oxc_syntax from 0.133.0 to 0.135.0 by @dependabot[bot] in https://github.com/moznion/cccc/pull/3
- Support `--exclude <GLOB>` option on each CLI by @moznion in https://github.com/moznion/cccc/pull/8

## [v0.2.0](https://github.com/moznion/cccc/compare/v0.1.0...v0.2.0) - 2026-06-09

- Support Rust project with cccc-rs by @moznion in https://github.com/moznion/cccc/pull/1
- Support Golang measurement by @moznion in https://github.com/moznion/cccc/pull/2

## [v0.1.0](https://github.com/moznion/cccc/commits/v0.1.0) - 2026-06-05

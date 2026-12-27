//! Makes every branch of an `#if` chain visible to the parser.
//!
//! The grammar parses only the first branch and turns everything from the
//! `#elif` / `#else` up to the matching `#endif` into one opaque
//! `preproc_else` token. A reader has to hold every variant in mind, so the
//! other branches must be measured too. [`parse`] rewrites the directives that
//! hide them — `#elif X` to `#  if X`, `#else` to spaces — and parses again.
//! Every byte offset, and thus every line number, stays the same; [`Arms`]
//! remembers what the rewritten directives were.
//!
//! The branches then sit one after another in the token stream, which is not
//! always valid C# (`#if A` / `if (a) {` / `#else` / `if (b) {` / `#endif`). A
//! chain whose rewrite adds syntax errors is left opaque: only its first
//! branch is measured.

use std::collections::BTreeSet;

use tree_sitter::{Node as TsNode, Parser, Tree};

/// Upper bound on the extra parses per file, so a file full of chains that
/// cannot be rewritten stays cheap. The chains left over remain opaque.
const MAX_REPARSES: usize = 64;

/// The rewritten directives, by byte offset.
#[derive(Clone, Default)]
pub(crate) struct Arms {
    /// Start of each `preproc_if` node that was an `#elif`.
    elifs: BTreeSet<usize>,
    /// Start of each blanked `#else`.
    elses: BTreeSet<usize>,
}

impl Arms {
    fn opens_chain(&self, node: TsNode) -> bool {
        node.kind() == "preproc_if" && !self.elifs.contains(&node.start_byte())
    }

    /// If `nodes` starts with an `#if` that is closed among them, the index of
    /// its `#endif`.
    pub(crate) fn chain_len(&self, nodes: &[TsNode]) -> Option<usize> {
        if !self.opens_chain(*nodes.first()?) {
            return None;
        }
        let mut depth = 0usize;
        nodes.iter().position(|&n| {
            if self.opens_chain(n) {
                depth += 1;
            } else if n.kind() == "preproc_endif" {
                depth -= 1;
            }
            depth == 0
        })
    }

    /// Where the branch opened by the directive `nodes[0]` ends: the index its
    /// next arm starts at, and whether that arm is an `#else`. `end` is the
    /// byte offset at which the chain ends.
    pub(crate) fn next_arm(&self, nodes: &[TsNode], end: usize) -> Option<(usize, bool)> {
        let mut depth = 0usize;
        for i in 1..=nodes.len() {
            let gap = nodes[i - 1].end_byte()..nodes.get(i).map_or(end, |n| n.start_byte());
            if depth == 0 && gap.start < gap.end && self.elses.range(gap).next().is_some() {
                return Some((i, true));
            }
            let Some(&node) = nodes.get(i) else { break };
            if self.opens_chain(node) {
                depth += 1;
            } else if node.kind() == "preproc_endif" {
                depth = depth.saturating_sub(1);
            } else if depth == 0 && node.kind() == "preproc_if" {
                return Some((i, false));
            }
        }
        None
    }
}

/// A parsed version of the source and its number of syntax errors.
struct Parsed {
    tree: Tree,
    source: String,
    arms: Arms,
    errors: usize,
}

/// Parse `source` with as many `#elif` / `#else` branches exposed as parse
/// cleanly. Returns the tree, the rewritten source it was parsed from, and the
/// rewritten directives.
pub(crate) fn parse(parser: &mut Parser, source: String) -> Option<(Tree, String, Arms)> {
    let tree = parser.parse(&source, None)?;
    let errors = count_errors(tree.root_node());
    let mut parsed = Parsed {
        tree,
        source,
        arms: Arms::default(),
        errors,
    };
    let mut budget = MAX_REPARSES;
    let mut rejected = BTreeSet::new();
    // Each round exposes one nesting level: a branch may hold further chains.
    loop {
        let mut hidden = Vec::new();
        collect_hidden(parsed.tree.root_node(), &mut hidden);
        hidden.retain(|start| !rejected.contains(start));
        if hidden.is_empty() || budget == 0 {
            break;
        }
        expose(parser, &mut parsed, &hidden, &mut rejected, &mut budget);
    }
    Some((parsed.tree, parsed.source, parsed.arms))
}

/// Rewrite the chains whose hidden part starts at `hidden`, halving the set to
/// single out the ones that add syntax errors; those go to `rejected`.
fn expose(
    parser: &mut Parser,
    parsed: &mut Parsed,
    hidden: &[usize],
    rejected: &mut BTreeSet<usize>,
    budget: &mut usize,
) {
    if *budget == 0 {
        return;
    }
    *budget -= 1;
    let mut arms = parsed.arms.clone();
    let source = rewrite(&parsed.source, hidden, &mut arms);
    if let Some(tree) = parser.parse(&source, None) {
        let errors = count_errors(tree.root_node());
        if errors <= parsed.errors {
            *parsed = Parsed {
                tree,
                source,
                arms,
                errors,
            };
            return;
        }
    }
    if let [start] = hidden {
        rejected.insert(*start);
        return;
    }
    let (left, right) = hidden.split_at(hidden.len() / 2);
    expose(parser, parsed, left, rejected, budget);
    expose(parser, parsed, right, rejected, budget);
}

/// Rewrite the `#elif` / `#else` directives of the chains whose hidden part
/// starts at `hidden`, recording them in `arms`. Nested chains are untouched.
fn rewrite(source: &str, hidden: &[usize], arms: &mut Arms) -> String {
    let mut out = source.to_string();
    for &start in hidden {
        let mut depth = 0usize;
        let mut offset = start;
        for line in source[start..].split_inclusive('\n') {
            let content = line.trim_end_matches(['\n', '\r']);
            match directive(content) {
                Some((_, "if")) => depth += 1,
                Some((_, "endif")) if depth == 0 => break,
                Some((_, "endif")) => depth -= 1,
                Some((at, "elif")) if depth == 0 => {
                    let at = offset + at;
                    out.replace_range(at..at + 4, "  if");
                    arms.elifs.insert(at + 2);
                }
                Some((_, "else")) if depth == 0 => {
                    out.replace_range(offset..offset + content.len(), &" ".repeat(content.len()));
                    arms.elses.insert(offset);
                }
                _ => {}
            }
            offset += line.len();
        }
    }
    out
}

/// The preprocessor keyword a line starts with, and its offset in the line.
fn directive(line: &str) -> Option<(usize, &str)> {
    let rest = line.trim_start().strip_prefix('#')?.trim_start();
    let len = rest
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(rest.len());
    Some((line.len() - rest.len(), &rest[..len]))
}

/// The start of every opaque `#elif` / `#else` token, in source order.
fn collect_hidden(node: TsNode, out: &mut Vec<usize>) {
    if node.kind() == "preproc_else" {
        out.push(node.start_byte());
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_hidden(child, out);
    }
}

fn count_errors(node: TsNode) -> usize {
    if !node.has_error() {
        return 0;
    }
    let mut cursor = node.walk();
    usize::from(node.is_error() || node.is_missing())
        + node.children(&mut cursor).map(count_errors).sum::<usize>()
}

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
//! chain whose rewrite adds syntax errors is left opaque in the main tree.
//! Each of its other branches is parsed in a variant of the source, where that
//! branch takes the place of the first one, and only the nodes inside the
//! branch are measured from there.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use tree_sitter::{Node as TsNode, Parser, Tree};

/// Upper bound on the extra parses per file, so a file full of chains that
/// cannot be rewritten stays cheap. The branches left over are reported.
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

/// A branch that only a variant of the source exposes.
pub(crate) struct HiddenArm {
    /// Index into [`Parsed::variants`]; `None` if the budget ran out.
    pub(crate) variant: Option<usize>,
    /// Start of the `preproc_if` node an `#elif` was rewritten to; `None` for
    /// an `#else`.
    pub(crate) elif: Option<usize>,
    /// Start of the directive's line.
    pub(crate) start: usize,
    /// The code of the branch.
    pub(crate) body: Range<usize>,
}

/// A parsed version of the source.
pub(crate) struct Parsed {
    pub(crate) tree: Tree,
    /// The rewritten source `tree` was parsed from.
    pub(crate) source: String,
    pub(crate) arms: Arms,
    /// The branches still opaque in `tree`, by the start of the `preproc_if`
    /// that opens their chain.
    pub(crate) hidden: BTreeMap<usize, Vec<HiddenArm>>,
    /// Versions of the source in which hidden branches are active.
    pub(crate) variants: Vec<Parsed>,
    errors: usize,
}

/// An opaque chain: where its `#if` node and its `preproc_else` token start,
/// and how many other opaque chains enclose it.
struct Chain {
    opener: usize,
    hidden: usize,
    level: usize,
}

/// Parse `source` so that every `#elif` / `#else` branch is exposed, either in
/// the main tree or in a variant.
pub(crate) fn parse(parser: &mut Parser, source: String) -> Option<Parsed> {
    let mut budget = MAX_REPARSES;
    parse_version(
        parser,
        source,
        Arms::default(),
        &BTreeSet::new(),
        &mut budget,
    )
}

/// `skip` holds the opaque tokens that another version takes care of.
fn parse_version(
    parser: &mut Parser,
    source: String,
    arms: Arms,
    skip: &BTreeSet<usize>,
    budget: &mut usize,
) -> Option<Parsed> {
    let tree = parser.parse(&source, None)?;
    let errors = count_errors(tree.root_node());
    let mut parsed = Parsed {
        tree,
        source,
        arms,
        hidden: BTreeMap::new(),
        variants: Vec::new(),
        errors,
    };
    let mut rejected = skip.clone();
    // Each round exposes one nesting level: a branch may hold further chains.
    loop {
        let mut hidden = Vec::new();
        collect_hidden(parsed.tree.root_node(), &mut hidden);
        hidden.retain(|start| !rejected.contains(start));
        if hidden.is_empty() || *budget == 0 {
            break;
        }
        expose(parser, &mut parsed, &hidden, &mut rejected, budget);
    }
    add_variants(parser, &mut parsed, skip, budget);
    Some(parsed)
}

/// Parse the branches that stayed opaque. The n-th variant of a nesting level
/// activates the n-th hidden branch of all its chains at once: chains that
/// split one construct between them usually test the same symbols.
fn add_variants(
    parser: &mut Parser,
    parsed: &mut Parsed,
    skip: &BTreeSet<usize>,
    budget: &mut usize,
) {
    let mut chains = opaque_chains(parsed);
    chains.retain(|c| !skip.contains(&c.hidden));
    let levels = chains.iter().map(|c| c.level + 1).max().unwrap_or(0);
    for level in 0..levels {
        let (active, others): (Vec<_>, Vec<_>) = chains.iter().partition(|c| c.level == level);
        let mut active: Vec<_> = active
            .into_iter()
            .map(|c| {
                let (arms, end) = split_arms(&parsed.source, c.hidden);
                (c.opener, arms, end)
            })
            .collect();
        let mut skip = skip.clone();
        skip.extend(others.iter().map(|c| c.hidden));
        let count = active.iter().map(|(_, arms, _)| arms.len()).max();
        for n in 0..count.unwrap_or(0) {
            if *budget == 0 {
                break;
            }
            *budget -= 1;
            let source = activate(&parsed.source, &active, n);
            let arms = parsed.arms.clone();
            let Some(variant) = parse_version(parser, source, arms, &skip, budget) else {
                break;
            };
            for (_, arms, _) in &mut active {
                if let Some(arm) = arms.get_mut(n) {
                    arm.variant = Some(parsed.variants.len());
                }
            }
            parsed.variants.push(variant);
        }
        for (opener, arms, _) in active {
            parsed.hidden.insert(opener, arms);
        }
    }
}

/// The chains whose `#elif` / `#else` part is opaque in `parsed`.
fn opaque_chains(parsed: &Parsed) -> Vec<Chain> {
    let mut directives = Vec::new();
    collect_directives(parsed.tree.root_node(), &mut directives);
    // Per `#if` in source order: its start, the enclosing `#if`, and its
    // opaque token. The enclosing one always comes first.
    let mut ifs: Vec<(usize, Option<usize>, Option<usize>)> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for node in directives {
        if parsed.arms.opens_chain(node) {
            ifs.push((node.start_byte(), open.last().copied(), None));
            open.push(ifs.len() - 1);
        } else if node.kind() == "preproc_endif" {
            open.pop();
        } else if node.kind() == "preproc_else"
            && let Some(&top) = open.last()
        {
            ifs[top].2 = Some(node.start_byte());
        }
    }
    let mut inner_levels: Vec<usize> = Vec::with_capacity(ifs.len());
    let mut chains = Vec::new();
    for (opener, parent, hidden) in ifs {
        let level = parent.map_or(0, |p| inner_levels[p]);
        inner_levels.push(level + usize::from(hidden.is_some()));
        if let Some(hidden) = hidden {
            chains.push(Chain {
                opener,
                hidden,
                level,
            });
        }
    }
    chains
}

fn collect_directives<'t>(node: TsNode<'t>, out: &mut Vec<TsNode<'t>>) {
    if matches!(node.kind(), "preproc_if" | "preproc_else" | "preproc_endif") {
        out.push(node);
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_directives(child, out);
    }
}

/// The branches of the opaque token at `start`, and the end of the chain.
fn split_arms(source: &str, start: usize) -> (Vec<HiddenArm>, usize) {
    let mut arms: Vec<HiddenArm> = Vec::new();
    let end = scan_arms(source, start, |line, elif, content| {
        if let Some(last) = arms.last_mut() {
            last.body.end = line;
        }
        arms.push(HiddenArm {
            variant: None,
            elif: elif.map(|at| at + 2),
            start: line,
            body: line + content.len()..source.len(),
        });
    });
    if let Some(last) = arms.last_mut() {
        last.body.end = end;
    }
    (arms, end)
}

/// Replace the first branch of each chain with its `n`-th hidden one (the last
/// if it has fewer), blanking the rest of the chain.
fn activate(source: &str, chains: &[(usize, Vec<HiddenArm>, usize)], n: usize) -> String {
    let mut out = source.as_bytes().to_vec();
    for (opener, arms, end) in chains {
        let Some(arm) = arms.get(n).or(arms.last()) else {
            continue;
        };
        let line = source[..*opener].rfind('\n').map_or(0, |i| i + 1);
        blank(&mut out[line..arm.start]);
        blank(&mut out[arm.body.end..*end]);
        if let Some(at) = arm.elif {
            out[at - 2..at + 2].copy_from_slice(b"  if");
        } else {
            // An `#else` has no directive to keep, so its `#endif` goes too.
            blank(&mut out[arm.start..arm.body.start]);
            let len = source[*end..].find('\n').unwrap_or(source.len() - end);
            blank(&mut out[*end..end + len]);
        }
    }
    String::from_utf8(out).expect("whole lines and ASCII keywords were replaced")
}

/// Overwrite everything but line breaks with spaces.
fn blank(bytes: &mut [u8]) {
    for b in bytes {
        if !matches!(b, b'\n' | b'\r') {
            *b = b' ';
        }
    }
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
            parsed.tree = tree;
            parsed.source = source;
            parsed.arms = arms;
            parsed.errors = errors;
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
        scan_arms(source, start, |line, elif, content| {
            if let Some(at) = elif {
                out.replace_range(at..at + 4, "  if");
                arms.elifs.insert(at + 2);
            } else {
                out.replace_range(line..line + content.len(), &" ".repeat(content.len()));
                arms.elses.insert(line);
            }
        });
    }
    out
}

/// Call `f` for each `#elif` / `#else` line of the chain whose hidden part
/// starts at `start` — with the line's offset, the offset of the `elif`
/// keyword if it is one, and its text — and return where the `#endif` line
/// starts. Nested chains are passed over.
fn scan_arms(source: &str, start: usize, mut f: impl FnMut(usize, Option<usize>, &str)) -> usize {
    let mut depth = 0usize;
    let mut offset = start;
    for line in source[start..].split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        match directive(content) {
            Some((_, "if")) => depth += 1,
            Some((_, "endif")) if depth == 0 => break,
            Some((_, "endif")) => depth -= 1,
            Some((at, "elif")) if depth == 0 => f(offset, Some(offset + at), content),
            Some((_, "else")) if depth == 0 => f(offset, None, content),
            _ => {}
        }
        offset += line.len();
    }
    offset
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

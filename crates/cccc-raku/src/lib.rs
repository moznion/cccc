//! Raku adapter: lowers the RakuAST tree that [mutsu-syntax] builds into
//! [`cccc_core::ir`].
//!
//! mutsu-syntax runs no code, so syntax or names that a `use`d module adds are
//! parse errors here, not constructs this crate forgot. Nodes are matched by
//! their RakuAST class names and not through mutsu's own AST, which is internal
//! to mutsu.
//!
//! [mutsu-syntax]: https://github.com/tokuhirom/mutsu/tree/main/crates/mutsu-syntax

use std::path::Path;

use cccc_core::guard;
use cccc_core::ir::{LogicalOp, Node, SwitchCase};
use cccc_core::report::FileReport;
use mutsu_syntax::rakuast::{origin::origin_of, unit_source::LINE_ATTR};
use mutsu_syntax::{
    Diagnostic, Item, ItemView, RakuAstField, RakuAstFieldValue as Value, RakuAstNode,
};

/// File extensions analyzed by default (when `--ext` is not given): the ones
/// Raku recommends and the older Raku-only ones. The historic `.t`, `.pl`
/// and `.pm` are left to Perl; routing them here also means taking them from
/// Perl (`--ext perl=pl,pm --ext raku=…,t`), since an extension goes to the
/// language registered first.
pub const DEFAULT_EXTS: &[&str] = &["raku", "rakumod", "rakutest", "p6", "pm6", "pl6", "t6"];

/// Parse `source` and produce its [`FileReport`], scoring via the core engine.
pub fn analyze_source(path: &Path, source: &str) -> FileReport {
    guard::analyze(path, source, to_ir)
}

// The parse, the walk and the drop of the tree recurse per nesting level, so
// they run on a dedicated stack with mutsu's guard armed: a too-deep file is a
// parse error, not a stack overflow
// (https://github.com/tokuhirom/mutsu/issues/22627). 512 MiB scores a
// 300,000-term infix chain in a release build on arm64 macOS.
#[cfg(not(target_family = "wasm"))]
const PARSE_STACK: usize = 512 << 20;

/// Parse `source` and lower it to the complexity IR, returning the unit-level
/// nodes plus any parse-error messages. When mutsu cannot parse a statement it
/// skips it and the rest is still lowered.
#[cfg(not(target_family = "wasm"))]
pub fn to_ir(_path: &Path, source: &str) -> (Vec<Node>, Vec<String>) {
    std::thread::scope(|scope| {
        match std::thread::Builder::new()
            .stack_size(PARSE_STACK)
            .spawn_scoped(scope, || {
                mutsu_syntax::arm_stack_guard(PARSE_STACK - (8 << 20));
                parse_to_ir(source)
            }) {
            Ok(worker) => worker
                .join()
                .unwrap_or_else(|err| std::panic::resume_unwind(err)),
            Err(err) => (Vec::new(), vec![format!("cannot start Raku parser: {err}")]),
        }
    })
}

/// WebAssembly has no threads to give a dedicated stack to, so the parse runs
/// on the stack [`guard::analyze`] has switched to there, or on a fresh one
/// when called without it. Either way the guard is armed with what is left of
/// that stack, as measured here: a floor left over from an earlier call, on a
/// stack since freed, would refuse every parse.
#[cfg(target_family = "wasm")]
pub fn to_ir(_path: &Path, source: &str) -> (Vec<Node>, Vec<String>) {
    stacker::maybe_grow(guard::STACK_SIZE / 2, guard::STACK_SIZE, || {
        if let Some(remaining) = stacker::remaining_stack() {
            mutsu_syntax::arm_stack_guard(remaining);
        }
        parse_to_ir(source)
    })
}

fn parse_to_ir(source: &str) -> (Vec<Node>, Vec<String>) {
    let parsed = mutsu_syntax::parse(source, &mutsu_syntax::ParseOptions::default());
    // mutsu-syntax can report the same RakuAST failure more than once.
    let mut seen = std::collections::HashSet::new();
    let errors: Vec<String> = parsed
        .diagnostics
        .iter()
        .map(error_message)
        .filter(|message| seen.insert(message.clone()))
        .collect();
    let mut builder = Builder::default();
    builder.stack.push(Vec::new());
    if let Some(tree) = parsed.tree() {
        builder.unit_line = unit_declaration_line(tree, source);
        builder.visit(tree);
    }
    (builder.stack.pop().unwrap_or_default(), errors)
}

fn error_message(err: &Diagnostic) -> String {
    let msg = err.message.lines().next().unwrap_or("parse error");
    match err.line {
        Some(line) => format!("syntax error at line {line}: {msg}"),
        None => format!("syntax error: {msg}"),
    }
}

fn class(node: &RakuAstNode) -> &'static str {
    let name = node.class.printed_name();
    name.strip_prefix("RakuAST::").unwrap_or(name)
}

fn line_of(node: &RakuAstNode) -> Option<u32> {
    let origin = origin_of(node)?;
    let line = match origin.view() {
        ItemView::Int(line) => Some(line),
        _ => origin.attr_int(LINE_ATTR),
    }?;
    u32::try_from(line).ok()
}

/// Fields mutsu keeps for its own use, which its printed tree (`.AST.raku`)
/// leaves out. Some copy code that is also in a shown field, so walking them
/// would score it twice. mutsu-syntax has no public way to ask for the shown
/// fields only, so the (class, field) pairs are listed here.
const HIDDEN_FIELDS: &[(&str, &str)] = &[
    ("Parameter", "array-shape"),
    ("ParameterTarget::Var", "declaration"),
    ("Regex::Interpolation", "source-alias"),
    ("Sub", "source-signature-alternates"),
    ("Type::Enum", "implicit-traits"),
    ("VarDeclaration::Signature", "attribute-group-members"),
];

fn shown_fields(node: &RakuAstNode) -> impl Iterator<Item = &RakuAstField> {
    let class = class(node);
    node.fields.iter().filter(move |f| {
        !f.name
            .is_some_and(|name| HIDDEN_FIELDS.contains(&(class, name)))
    })
}

/// Whether `item`, held by `parent`'s `traits`, is the implicit `will build`
/// trait mutsu adds to an attribute with a default. It carries a copy of the
/// `initializer`, which is walked already: without this check,
/// `has $.x = $a // $b` would score its `//` twice.
fn is_implicit_will_build(parent: &RakuAstNode, field: &RakuAstField, item: &Item) -> bool {
    field.name == Some("traits")
        && class(parent).starts_with("VarDeclaration::")
        && field_node(parent, "initializer").is_some()
        && item
            .node_of()
            .is_some_and(|trait_| class(trait_) == "Trait::WillBuild")
}

fn items(value: &Value) -> &[Item] {
    match value {
        Value::Node(item) => std::slice::from_ref(item),
        Value::List(items) => items,
        Value::Adverb(_) => &[],
    }
}

fn field<'a>(node: &'a RakuAstNode, name: &str) -> Option<&'a Value> {
    node.fields
        .iter()
        .find(|f| f.name == Some(name))
        .map(|f| &f.value)
}

fn field_node<'a>(node: &'a RakuAstNode, name: &str) -> Option<&'a RakuAstNode> {
    match field(node, name)? {
        Value::Node(item) => item.node_of(),
        _ => None,
    }
}

fn field_str<'a>(node: &'a RakuAstNode, name: &str) -> Option<&'a str> {
    match field(node, name)? {
        Value::Node(item) => item.as_str(),
        _ => None,
    }
}

fn is_private(node: &RakuAstNode) -> bool {
    matches!(field(node, "private"), Some(Value::Node(item)) if matches!(item.view(), ItemView::Bool(true)))
}

fn positional(node: &RakuAstNode) -> impl DoubleEndedIterator<Item = &Item> {
    node.fields
        .iter()
        .filter(|f| f.name.is_none())
        .flat_map(|f| items(&f.value))
}

fn first_node(node: &RakuAstNode) -> Option<&RakuAstNode> {
    positional(node).next().and_then(Item::node_of)
}

fn field_nodes<'a>(node: &'a RakuAstNode, name: &str) -> Vec<&'a RakuAstNode> {
    field(node, name)
        .map(items)
        .unwrap_or_default()
        .iter()
        .filter_map(Item::node_of)
        .collect()
}

fn name_text(node: &RakuAstNode) -> Option<String> {
    // A name whose colonpairs are written in a form other than `:key<word>`
    // (`infix:['<«']`, `tok:sym(MARK)`) also keeps the flat name mutsu uses
    // itself (`infix:<<«>`, `tok:sym<Q>`).
    if let Some(name) = field_str(node, "canonical-name") {
        return Some(name.to_string());
    }
    let parts: Vec<&str> = positional(node)
        .chain(field(node, "parts").map(items).unwrap_or_default())
        .filter_map(|part| match part.node_of() {
            Some(part) if class(part) == "Name::Part::Simple" => {
                positional(part).find_map(Item::as_str)
            }
            Some(_) => None,
            None => part.as_str(),
        })
        .collect();
    if parts.is_empty() {
        return None;
    }
    let mut name = parts.join("::");
    if let [pair] = field_nodes(node, "colonpairs").as_slice() {
        // `infix:<+>`, a grammar candidate such as `term:sym<foo>`, or a
        // bare key such as `statement:block`.
        let keyed = || {
            let key = field_str(pair, "key").filter(|_| class(pair) == "ColonPair::Value")?;
            Some((key, field_node(pair, "value").and_then(quoted_name)?))
        };
        if let Some((key, symbol)) = quoted_name(pair).map(|s| ("", s)).or_else(keyed) {
            name.push_str(&format!(":{key}<{symbol}>"));
        } else if class(pair) == "ColonPair::True"
            && let Some(key) = positional(pair).find_map(Item::as_str)
        {
            name.push_str(&format!(":{key}"));
        }
    }
    Some(name)
}

fn term_name(node: &RakuAstNode) -> Option<String> {
    first_node(node).and_then(name_text)
}

fn quoted_name(node: &RakuAstNode) -> Option<String> {
    let [segment] = items(field(node, "segments")?) else {
        return None;
    };
    let literal = segment.node_of()?;
    if class(literal) != "StrLiteral" {
        return None;
    }
    positional(literal).next()?.as_str().map(str::to_owned)
}

/// A semicolon MAIN absorbs the rest of the unit. mutsu omits its
/// origin, so advance from the preceding statement's end (a character
/// offset) over terminators and trivia to the start of the declaration.
fn unit_declaration_line(tree: &RakuAstNode, source: &str) -> u32 {
    let mut stmts = positional(tree).filter_map(Item::node_of).rev();
    let Some(last) = stmts.next() else { return 1 };
    if line_of(last).is_some() || field_node(last, "expression").is_none_or(|n| class(n) != "Sub") {
        return 1;
    }
    let end = stmts
        .find_map(|stmt| origin_of(stmt)?.attr_int("to"))
        .unwrap_or(0);
    let at = source
        .char_indices()
        .nth(end as usize)
        .map_or(source.len(), |(i, _)| i);
    let mut rest = source[at..].trim_start_matches('\u{feff}');
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ';');
        if rest.starts_with('#') {
            rest = after_comment(rest);
        } else if rest.starts_with('=') {
            rest = after_pod(rest);
        } else {
            break;
        }
    }
    source[..source.len() - rest.len()]
        .bytes()
        .filter(|&c| c == b'\n')
        .count() as u32
        + 1
}

fn after_pod(input: &str) -> &str {
    let mut lines = input.split_inclusive('\n');
    let first = lines.next().unwrap_or_default();
    let directive = first.split_whitespace().next();
    let mut depth = match directive {
        Some("=finish") => return "",
        Some("=begin") => 1,
        Some("=end") => return &input[first.len()..],
        _ => 0,
    };
    let mut offset = first.len();
    for line in lines {
        let trimmed = line.trim_start();
        if depth == 0 && (trimmed.is_empty() || trimmed.starts_with('=')) {
            break;
        }
        offset += line.len();
        match trimmed.split_whitespace().next() {
            Some("=begin") => depth += 1,
            Some("=end") => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
    }
    &input[offset..]
}

fn after_comment(input: &str) -> &str {
    mutsu_syntax::source_comments::skip_bracketed_comment(input)
        .unwrap_or_else(|| input.find('\n').map_or("", |i| &input[i..]))
}

fn returns_whatever(node: &RakuAstNode) -> bool {
    let signature = field_node(node, "signature").and_then(|s| field_node(s, "returns"));
    let traits = field_nodes(node, "traits")
        .into_iter()
        .filter(|t| class(t) == "Trait::Returns")
        .filter_map(first_node);
    signature
        .into_iter()
        .chain(traits)
        .any(|ty| class(ty) == "Type::Simple" && term_name(ty).as_deref() == Some("Whatever"))
}

fn statements(node: &RakuAstNode) -> Vec<&RakuAstNode> {
    match class(node) {
        "StatementList" => positional(node).filter_map(Item::node_of).collect(),
        "Block" | "PointyBlock" | "Blockoid" => node
            .fields
            .iter()
            .flat_map(|f| items(&f.value))
            .filter_map(Item::node_of)
            .filter(|n| matches!(class(n), "Blockoid" | "StatementList"))
            .flat_map(statements)
            .collect(),
        _ => Vec::new(),
    }
}

/// Peel only single, unmodified expressions so folding cannot skip other code.
fn unparenthesized(mut node: &RakuAstNode) -> Option<&RakuAstNode> {
    while class(node) == "Circumfix::Parentheses" {
        let list = first_node(node)?;
        let mut entries = positional(list);
        let stmt = entries.next()?.node_of()?;
        if class(list) != "SemiList" || entries.next().is_some() {
            return None;
        }
        node = sole_expression(stmt)?;
    }
    Some(node)
}

/// The expression of a plain expression statement: no label, no modifier.
fn sole_expression(stmt: &RakuAstNode) -> Option<&RakuAstNode> {
    if class(stmt) == "Statement::Expression" && stmt.fields.len() == 1 {
        field_node(stmt, "expression")
    } else {
        None
    }
}

fn logical_op(infix: &RakuAstNode) -> Option<LogicalOp> {
    if class(infix) != "Infix" {
        return None;
    }
    match positional(infix).next()?.as_str()? {
        "&&" | "and" | "andthen" => Some(LogicalOp::And),
        "||" | "or" => Some(LogicalOp::Or),
        "//" | "orelse" | "notandthen" => Some(LogicalOp::Coalesce),
        // `^^` / `xor` add nothing, as in the Perl adapter.
        _ => None,
    }
}

fn applied_logical(node: &RakuAstNode) -> Option<LogicalOp> {
    match class(node) {
        "ApplyInfix" | "ApplyListInfix" => logical_op(field_node(node, "infix")?),
        _ => None,
    }
}

fn operands(node: &RakuAstNode) -> Vec<&Item> {
    let names: &[&str] = if class(node) == "ApplyInfix" {
        &["left", "right"]
    } else {
        &["operands"]
    };
    names
        .iter()
        .filter_map(|n| field(node, n))
        .flat_map(items)
        .collect()
}

/// The body of a `when`/`default`. mutsu-syntax builds `when C -> $v { … }`
/// as a block that calls the pointy block (`{ (-> $v { … })() }`); that
/// pointy block is the body, not a closure value.
fn arm_body(stmt: &RakuAstNode) -> Option<&RakuAstNode> {
    let body = field_node(stmt, "body")?;
    if let [only] = statements(body).as_slice()
        && let Some(call) = sole_expression(only)
        && class(call) == "ApplyPostfix"
        && field_node(call, "postfix")
            .is_some_and(|p| class(p) == "Call::Term" && field_node(p, "args").is_none())
        && let Some(pointy) = field_node(call, "operand")
        && class(pointy) == "PointyBlock"
    {
        return Some(pointy);
    }
    Some(body)
}

fn is_when(stmt: &RakuAstNode) -> bool {
    is_arm(stmt) && class(stmt) != "Statement::Default"
}

/// An arm of the block it stands in. `EXPR when C for LIST` is not one: its
/// `when` runs inside the modifier's loop.
fn is_block_arm(stmt: &RakuAstNode) -> bool {
    is_arm(stmt) && field(stmt, "loop-modifier").is_none()
}

fn is_arm(stmt: &RakuAstNode) -> bool {
    matches!(class(stmt), "Statement::When" | "Statement::Default")
        || field_node(stmt, "condition-modifier")
            .is_some_and(|m| class(m) == "StatementModifier::When")
}

/// What holds a node being visited: it decides whether a block there is a
/// statement's body (transparent) or a closure value (its own unit).
#[derive(Clone, Copy)]
enum Parent<'a> {
    None,
    /// A routine, pointy block or statement modifier owns this body.
    Body,
    Node(&'a RakuAstNode),
}

fn is_branch_modifier(kind: &str) -> bool {
    matches!(kind, "If" | "Unless" | "With" | "Without" | "When")
}

fn wrap_modifier(kind: &str, cond: Vec<Node>, mut lowered: Vec<Node>, arm: bool) -> Vec<Node> {
    match kind {
        // The switch or handler it is an arm of already counts the decision.
        "When" if arm => {
            lowered.extend(cond);
            lowered
        }
        _ if is_branch_modifier(kind) => vec![Node::Branch {
            test: cond,
            then: lowered,
            alternate: None,
        }],
        "For" | "While" | "Until" => {
            let mut body = cond;
            body.extend(lowered);
            vec![Node::Loop { body }]
        }
        _ => {
            let mut group = cond;
            group.extend(lowered);
            group
        }
    }
}

fn is_body_parent(parent: Parent, node: &RakuAstNode) -> bool {
    let c = match parent {
        Parent::Body => return true,
        Parent::None => return false,
        Parent::Node(holder) => class(holder),
    };
    if c == "Statement::Whenever" {
        return false;
    }
    if class(node) == "PointyBlock" && matches!(c, "Statement::Expression" | "StatementList") {
        return false;
    }
    c.starts_with("Statement")
        || matches!(
            c,
            "QuotedString"
                | "Heredoc"
                | "Regex::Block"
                | "Regex::Assertion::PredicateBlock"
                | "Regex::Assertion::InterpolatedBlock"
                | "Regex::Quantifier::BlockRange"
                | "Class"
                | "Role"
                | "Grammar"
                | "Module"
                | "Package"
                | "Knowhow"
                | "Native"
        )
}

#[derive(Default)]
struct Builder {
    unit_line: u32,
    labels: Vec<String>,
    stack: Vec<Vec<Node>>,
    /// Current unit name and kind. WhateverCode hides the enclosing unit.
    current: Option<(String, &'static str)>,
    /// The line of the nearest placed ancestor, for nodes without one.
    line: u32,
    /// Blocks entered within the current unit, its own included: `&?BLOCK`
    /// names the unit only at depth 1.
    blocks: usize,
}

impl Builder {
    fn emit(&mut self, node: Node) {
        self.stack.last_mut().expect("collector").push(node);
    }

    fn collect(&mut self, f: impl FnOnce(&mut Self)) -> Vec<Node> {
        self.stack.push(Vec::new());
        f(self);
        self.stack.pop().expect("collector")
    }

    fn collect_node(&mut self, node: Option<&RakuAstNode>) -> Vec<Node> {
        self.collect(|b| {
            if let Some(node) = node {
                b.visit(node);
            }
        })
    }

    /// What a `source` or `condition` holds (`for { … } -> $x { … }`) is a
    /// value, not `node`'s body.
    fn visit_fields(&mut self, node: &RakuAstNode) {
        self.visit_fields_as(node, |name| {
            Some(match name {
                Some("source" | "condition") => Parent::None,
                _ => Parent::Node(node),
            })
        });
    }

    /// `parent_of` returns `None` for a field to skip.
    fn visit_fields_as<'n>(
        &mut self,
        node: &'n RakuAstNode,
        parent_of: impl Fn(Option<&str>) -> Option<Parent<'n>>,
    ) {
        for f in shown_fields(node) {
            let Some(parent) = parent_of(f.name) else {
                continue;
            };
            for item in items(&f.value) {
                if !is_implicit_will_build(node, f, item) {
                    self.visit_item(item, parent);
                }
            }
        }
    }

    fn visit_item(&mut self, item: &Item, parent: Parent) {
        if let Some(node) = item.node_of() {
            self.visit_in(node, parent);
            return;
        }
        // A pair is a Pod block's `config` entry, with no code to score; any
        // other leaf is a literal.
        if let ItemView::List(items) = item.view() {
            for item in items {
                self.visit_item(item, parent);
            }
        }
    }

    fn visit(&mut self, node: &RakuAstNode) {
        self.visit_in(node, Parent::None);
    }

    fn visit_in(&mut self, node: &RakuAstNode, parent: Parent) {
        let saved = self.line;
        if let Some(line) = line_of(node) {
            self.line = line;
        }
        let depth = self.labels.len();
        for label in field_nodes(node, "labels") {
            if let Some(name) = positional(label).find_map(Item::as_str) {
                self.labels.push(name.to_owned());
            }
        }
        let lower = |b: &mut Self| {
            if field(node, "thunk").is_some() {
                let outer = b.current.take();
                b.lower(node, parent);
                b.current = outer;
            } else {
                b.lower(node, parent);
            }
        };
        if class(node) == "Blockoid" {
            self.in_block(lower);
        } else {
            lower(self);
        }
        self.labels.truncate(depth);
        self.line = saved;
    }

    /// `statements` skips a block's `Blockoid`, so code that walks them directly
    /// enters the block here.
    fn in_block(&mut self, f: impl FnOnce(&mut Self)) {
        self.blocks += 1;
        f(self);
        self.blocks -= 1;
    }

    fn visit_body(&mut self, body: &RakuAstNode) {
        match class(body) {
            "Block" | "PointyBlock" => self.visit_fields(body),
            _ => self.visit(body),
        }
    }

    fn collect_body(&mut self, body: Option<&RakuAstNode>) -> Vec<Node> {
        self.collect(|b| {
            if let Some(body) = body {
                b.visit_body(body);
            }
        })
    }

    fn lower(&mut self, node: &RakuAstNode, parent: Parent) {
        match class(node) {
            "Sub" | "Method" | "Submethod" => self.routine(node),
            "Block" | "PointyBlock" if is_body_parent(parent, node) => self.visit_body(node),
            "Block" | "PointyBlock" => self.unit("<block>".into(), "block", node),
            "TokenDeclaration" => self.regex_declaration("token", node),
            "RuleDeclaration" => self.regex_declaration("rule", node),
            "RegexDeclaration" => self.regex_declaration("regex", node),
            "Statement::If" | "Statement::Unless" | "Statement::With" | "Statement::Without" => {
                self.branch(node);
            }
            "Statement::When" => {
                let test = self.collect_node(field_node(node, "condition"));
                let then = self.collect_body(arm_body(node));
                self.emit(Node::Branch {
                    test,
                    then,
                    alternate: None,
                });
            }
            "Statement::Default" => {
                let body = self.collect_body(arm_body(node));
                self.emit(Node::Group(body));
            }
            "Statement::For"
            | "Statement::Loop"
            | "Statement::Loop::While"
            | "Statement::Loop::Until"
            | "Statement::Loop::RepeatWhile"
            | "Statement::Loop::RepeatUntil" => {
                let body = self.collect(|b| b.visit_fields(node));
                self.emit(Node::Loop { body });
            }
            "Statement::Given" => self.given(node),
            "StatementList"
                if statements(node)
                    .iter()
                    .any(|s| is_when(s) && is_block_arm(s)) =>
            {
                self.when_block(node);
            }
            "Statement::Catch" | "Statement::Control" | "StatementPrefix::Phaser::Quit" => {
                // CATCH and CONTROL hold their block as `body`, QUIT as its
                // operand.
                if let Some(body) = field_node(node, "body").or_else(|| first_node(node)) {
                    self.catch(body);
                }
            }
            "Statement::Expression" => self.statement(node, parent, false),
            "Ternary" => {
                let test = self.collect_node(field_node(node, "condition"));
                let then = self.collect_node(field_node(node, "then"));
                let alternate = self.collect_node(field_node(node, "else"));
                self.emit(Node::Conditional {
                    test,
                    then,
                    alternate,
                });
            }
            "ApplyInfix" | "ApplyListInfix" => match applied_logical(node) {
                Some(op) => {
                    let mut runs = Vec::new();
                    self.fold(node, op, &mut runs);
                    self.emit(Node::Logical { op, operands: runs });
                }
                None => self.visit_fields(node),
            },
            "Infix" | "Prefix" | "Postfix" => self.operator_call(node),
            "Var::Attribute::Public" => {
                if let Some((_, name)) = field_str(node, "name").and_then(|v| v.split_once('.')) {
                    self.named_call(name.to_owned(), true);
                }
                self.visit_fields(node);
            }
            "ApplyPostfix" | "Term::TopicCall" => self.postfix_call(node),
            "Call::Name" | "Call::Name::WithoutParentheses" => self.call(node),
            "Call::BlockMethod" => {
                self.code_call(field_node(node, "block"));
                self.visit_fields(node);
            }
            "Call::Method"
            | "Call::PrivateMethod"
            | "Call::NameAsMethod"
            | "Call::QuotedMethod" => self.method_call(node, parent),
            _ => self.visit_fields(node),
        }
    }

    /// An operator in an operator sub: its own operator (`infix:<+>` in
    /// `sub infix:<+>`) is a call by that name.
    fn operator_call(&mut self, node: &RakuAstNode) {
        if self
            .current
            .as_ref()
            .is_some_and(|(name, _)| name.contains(":<"))
            && let Some(symbol) =
                field_str(node, "operator").or_else(|| positional(node).find_map(Item::as_str))
        {
            self.named_call(
                format!("{}:<{symbol}>", class(node).to_ascii_lowercase()),
                false,
            );
        }
        self.visit_fields(node);
    }

    fn postfix_call(&mut self, node: &RakuAstNode) {
        let call = if class(node) == "Term::TopicCall" {
            first_node(node)
        } else {
            field_node(node, "postfix")
        };
        let call = match call {
            Some(p) if class(p) == "MetaPostfix::Hyper" => first_node(p),
            other => other,
        };
        if call.is_some_and(|p| class(p) == "Call::Term") {
            self.code_call(field_node(node, "operand"));
        }
        if call.is_some_and(|p| field_str(p, "dispatch") == Some(".?")) {
            let body = self.collect(|b| b.visit_fields(node));
            self.emit(Node::NullGuard { body });
        } else {
            self.visit_fields(node);
        }
    }

    fn method_call(&mut self, node: &RakuAstNode, parent: Parent) {
        let name = field_node(node, "name").and_then(|name| {
            if class(node) == "Call::QuotedMethod" {
                quoted_name(name)
            } else {
                name_text(name)
            }
        });
        if let Some(mut callee) = name.filter(|name| !name.contains("::")) {
            if class(node) == "Call::PrivateMethod" || field_str(node, "dispatch") == Some("!") {
                callee.insert(0, '!');
            }
            let invocant = match parent {
                Parent::Node(n) => field_node(n, "operand"),
                _ => None,
            };
            if matches!(callee.as_str(), "next" | "last" | "redo") && self.labeled_jump(invocant) {
                self.emit(Node::Jump { labeled: true });
            } else {
                self.named_call(callee, class(node) != "Call::NameAsMethod");
            }
        }
        self.visit_fields(node);
    }

    fn routine(&mut self, node: &RakuAstNode) {
        if let Some(body) = field_node(node, "body") {
            if class(body) == "OnlyStar" {
                return;
            }
            if let [stmt] = statements(body).as_slice()
                && let Some(expr) = sole_expression(stmt)
                && (class(expr).starts_with("Stub::")
                    || (class(expr) == "Term::Whatever"
                        && expr.fields.is_empty()
                        && !returns_whatever(node)))
            {
                return;
            }
        }
        let mut name = field_node(node, "name")
            .and_then(name_text)
            .unwrap_or_else(|| "<anon>".into());
        // A private method lives apart from a public one of the same name, so
        // it is named as it is called (`!f`), and `self!f` matches only it.
        if is_private(node) {
            name.insert(0, '!');
        }
        let kind = match class(node) {
            "Method" => "method",
            "Submethod" => "submethod",
            _ => "sub",
        };
        self.unit(name, kind, node);
    }

    /// A regex declaration is a unit only when it holds Raku code; a plain
    /// pattern has nothing to score.
    fn regex_declaration(&mut self, kind: &'static str, node: &RakuAstNode) {
        let name = field_node(node, "name")
            .and_then(name_text)
            .unwrap_or_else(|| "<anon>".into());
        let mut has_block = false;
        // An empty `{}` only makes `$/` up to date for what follows it.
        mutsu_syntax::walk(node, &mut |n, _| {
            has_block |= class(n) == "Blockoid" && !statements(n).is_empty();
        });
        for unit in self.collect(|b| b.unit(name, kind, node)) {
            // Code can also stand outside a block: `<x($a || $b)>`, `:my $x = …;`.
            if has_block || matches!(&unit, Node::Function { body, .. } if !body.is_empty()) {
                self.emit(unit);
            }
        }
    }

    fn unit(&mut self, name: String, kind: &'static str, node: &RakuAstNode) {
        let line = if self.line == 0 && kind == "sub" && name == "MAIN" {
            self.unit_line
        } else {
            self.line
        };
        let outer = self.current.replace((name.clone(), kind));
        let outer_blocks = std::mem::take(&mut self.blocks);
        // A routine's own body (a `Blockoid`, or a pointy block's fields) is
        // the unit's body, not a nested closure.
        let body = self.collect(|b| {
            b.visit_fields_as(node, |name| (name != Some("name")).then_some(Parent::Body));
        });
        self.current = outer;
        self.blocks = outer_blocks;
        self.emit(Node::Function {
            name,
            kind: kind.into(),
            line,
            body,
        });
    }

    fn branch(&mut self, node: &RakuAstNode) {
        let test = self.collect_node(field_node(node, "condition"));
        let then = self.collect_body(field_node(node, "then").or_else(|| field_node(node, "body")));
        let arms = field_nodes(node, "elsifs");
        let mut alternate =
            field_node(node, "else").map(|e| Box::new(Node::Group(self.collect_body(Some(e)))));
        for arm in arms.iter().rev() {
            let test = self.collect_node(field_node(arm, "condition"));
            let then = self.collect_body(field_node(arm, "then"));
            alternate = Some(Box::new(Node::Branch {
                test,
                then,
                alternate,
            }));
        }
        self.emit(Node::Branch {
            test,
            then,
            alternate,
        });
    }

    fn given(&mut self, node: &RakuAstNode) {
        let topic = self.collect_node(field_node(node, "source"));
        self.emit(Node::Group(topic));
        if let Some(body) = field_node(node, "body") {
            self.visit_body(body);
        }
    }

    /// `when` works in any block that has a topic (a `given`, `for` or routine
    /// body, a `.map` block), so the arms of one block are one switch. A lone
    /// `default` always runs, so it makes none. The block's other statements are
    /// not arms and score at the block's own level.
    fn when_block(&mut self, list: &RakuAstNode) {
        let mut cases = Vec::new();
        let mut rest = Vec::new();
        for item in positional(list) {
            match item.node_of() {
                Some(stmt) if is_block_arm(stmt) => cases.push(SwitchCase {
                    is_default: !is_when(stmt),
                    body: self.collect(|b| b.visit_arm(stmt)),
                }),
                _ => {
                    let lowered = self.collect(|b| b.visit_item(item, Parent::Node(list)));
                    // Keep what precedes the first arm ahead of the switch.
                    if cases.is_empty() {
                        self.emit(Node::Group(lowered));
                    } else {
                        rest.extend(lowered);
                    }
                }
            }
        }
        self.emit(Node::Switch { cases });
        self.emit(Node::Group(rest));
    }

    /// Not a `Branch`: the switch or handler already counts the decision.
    fn visit_arm(&mut self, stmt: &RakuAstNode) {
        match class(stmt) {
            "Statement::When" | "Statement::Default" => {
                if let Some(cond) = field_node(stmt, "condition") {
                    self.visit(cond);
                }
                if let Some(body) = arm_body(stmt) {
                    self.visit_body(body);
                }
            }
            _ if is_arm(stmt) => self.statement(stmt, Parent::None, true),
            _ => self.visit(stmt),
        }
    }

    fn catch(&mut self, body: &RakuAstNode) {
        let stmts = statements(body);
        if !stmts.iter().any(|s| is_arm(s)) {
            let body = self.collect_body(Some(body));
            self.emit(Node::Catch { body });
            return;
        }
        self.in_block(|b| {
            for stmt in stmts {
                if is_arm(stmt) {
                    let body = b.collect(|b| b.visit_arm(stmt));
                    b.emit(Node::Catch { body });
                } else {
                    b.visit(stmt);
                }
            }
        });
    }

    fn statement(&mut self, node: &RakuAstNode, parent: Parent, arm: bool) {
        let mut modifiers = Vec::new();
        let mut rest = Vec::new();
        for item in shown_fields(node).flat_map(|f| items(&f.value)) {
            match item.node_of() {
                Some(m) if let Some(kind) = class(m).strip_prefix("StatementModifier::") => {
                    modifiers.push((kind, m));
                }
                _ => rest.push(item),
            }
        }
        // A pointy block under `if`/`unless`/`with`/`without`/`when`/`for`
        // runs, also when a `while`/`until`/`given` wraps that modifier;
        // under `while`/`until`/`given` alone it is only a value.
        let runs_pointy = modifiers
            .iter()
            .any(|(kind, _)| is_branch_modifier(kind) || *kind == "For");
        // `({ 1 })` is a value, not the statement's body; `({ 1 } given $x)`
        // runs.
        let given = modifiers.iter().any(|(kind, _)| *kind == "Given");
        let in_parens = matches!(parent, Parent::Node(n) if class(n) == "SemiList");
        let context = if runs_pointy {
            Parent::Body
        } else if in_parens && !given {
            Parent::None
        } else {
            Parent::Node(node)
        };
        let expression = self.collect(|b| {
            for item in &rest {
                b.visit_item(item, context);
            }
        });
        // Modifiers apply innermost-first: `EXPR if COND for LIST`.
        let mut lowered = expression;
        for (kind, modifier) in modifiers {
            // A modifier's operand (`… if { … }`) is a value.
            let cond = self.collect(|b| b.visit_fields_as(modifier, |_| Some(Parent::None)));
            lowered = wrap_modifier(kind, cond, lowered, arm);
        }
        for node in lowered {
            self.emit(node);
        }
    }

    fn labeled_jump(&self, target: Option<&RakuAstNode>) -> bool {
        target.is_some_and(|node| {
            class(node) == "Term::Name"
                && term_name(node).is_some_and(|name| self.labels.contains(&name))
        })
    }

    fn named_call(&mut self, name: String, method: bool) {
        if matches!(
            (&self.current, method),
            (Some((_, "sub")), false) | (Some((_, "method" | "submethod")), true)
        ) {
            self.emit(Node::Call { callee: Some(name) });
        }
    }

    fn self_call(&mut self, block: bool) {
        // `&?BLOCK` is the unit itself only in its own block (in a routine,
        // `&?BLOCK === &?ROUTINE`), not in a nested block or a signature.
        let Some((name, kind)) = &self.current else {
            return;
        };
        let own = if block {
            self.blocks == 1
        } else {
            *kind != "block"
        };
        if own {
            self.emit(Node::Call {
                callee: Some(name.clone()),
            });
        }
    }

    /// Only an invocation of a code variable counts as a call.
    fn code_call(&mut self, operand: Option<&RakuAstNode>) {
        let Some(var) = operand else { return };
        match class(var) {
            "Var::Compiler::Routine" => self.self_call(false),
            "Var::Compiler::Block" => self.self_call(true),
            "Var::Lexical" => {
                if let Some(name) = positional(var)
                    .next()
                    .and_then(Item::as_str)
                    .and_then(|name| name.strip_prefix('&'))
                {
                    self.named_call(name.to_owned(), false);
                }
            }
            "Var::Package" if field_str(var, "sigil") == Some("&") => {
                if let Some(name) = field_node(var, "name").and_then(name_text)
                    && name.starts_with("OUR::")
                {
                    self.sub_call(&name);
                }
            }
            // OUR::f() is a call on a literal lookup in the OUR stash.
            "ApplyPostfix" => {
                if let Some(stash) = field_node(var, "operand")
                    && class(stash) == "Term::Name"
                    && term_name(stash).as_deref() == Some("OUR")
                    && let Some(index) =
                        field_node(var, "postfix").and_then(|p| field_node(p, "index"))
                    && let Some(stmt) = first_node(index)
                    && let Some(name) = field_node(stmt, "expression").and_then(quoted_name)
                {
                    self.named_call(name, false);
                }
            }
            _ => {}
        }
    }

    fn call(&mut self, node: &RakuAstNode) {
        let name = field_node(node, "name")
            .and_then(name_text)
            .unwrap_or_default();
        match name.as_str() {
            "next" | "last" | "redo" | "goto"
                if self.labeled_jump(field_node(node, "args").and_then(first_node)) =>
            {
                self.emit(Node::Jump { labeled: true });
            }
            // Without parentheses, an unlabelled loop control is no call.
            "next" | "last" | "redo" if class(node) != "Call::Name" => {}
            "samewith" => self.self_call(false),
            // These dispatch to the next candidate, never the same one.
            "callsame" | "callwith" | "nextsame" | "nextwith" | "nextcallee" | "" => {}
            _ => self.sub_call(&name),
        }
        self.visit_fields(node);
    }

    fn sub_call(&mut self, name: &str) {
        let callee = name.strip_prefix("OUR::").unwrap_or(name);
        if !callee.contains("::") {
            self.named_call(callee.to_owned(), false);
        }
    }

    fn fold(&mut self, node: &RakuAstNode, op: LogicalOp, runs: &mut Vec<Node>) {
        for operand in operands(node) {
            match operand.node_of().and_then(unparenthesized) {
                Some(inner) if applied_logical(inner) == Some(op) => self.fold(inner, op, runs),
                _ => {
                    let lowered = self.collect(|b| b.visit_item(operand, Parent::None));
                    runs.push(Node::Group(lowered));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cccc_core::report::FunctionReport;

    fn report(src: &str) -> FileReport {
        analyze_source(Path::new("t.raku"), src)
    }

    /// The report of `src`, which must parse without errors.
    fn clean_report(src: &str) -> FileReport {
        let r = report(src);
        assert!(
            r.parse_errors.is_empty(),
            "parse errors: {:?}",
            r.parse_errors
        );
        r
    }

    fn find<'a>(fns: &'a [FunctionReport], name: &str) -> Option<&'a FunctionReport> {
        fns.iter().find_map(|f| {
            if f.name == name {
                Some(f)
            } else {
                find(&f.children, name)
            }
        })
    }

    /// The (cognitive, cyclomatic) scores of the unit `name` in `r`.
    fn score(r: &FileReport, name: &str) -> (u32, u32) {
        let f = find(&r.functions, name).unwrap_or_else(|| panic!("no function {name}"));
        (f.cognitive, f.cyclomatic)
    }

    fn scores(src: &str, name: &str) -> (u32, u32) {
        score(&clean_report(src), name)
    }

    // Units and stubs.

    #[test]
    fn unit_main_skips_pod_and_accepts_split_declarations() {
        for (src, line, expected) in [
            (
                "use v6.d;\n=begin pod\nunit sub MAIN();\n=end pod\n\nunit sub MAIN($x);\nsay $x if $x;",
                6,
                (1, 2),
            ),
            (
                "use v6.d;\n\nunit sub\n MAIN($x);\nsay $x if $x;",
                3,
                (1, 2),
            ),
            (
                "use v6.d;\n\n#| Entry point\nunit sub MAIN(\n Str $file\n);\nsay $file;",
                4,
                (0, 1),
            ),
        ] {
            let r = clean_report(src);
            assert_eq!(score(&r, "MAIN"), expected);
            assert_eq!(r.functions[0].line, line);
        }
    }

    #[test]
    fn stubs_are_not_units() {
        let src = "use NativeCall; sub c_abs(int32 --> int32) is native is symbol('abs') { * }; proto sub area(|) {*}; role Shape { method area { ... } }; sub stub { !!! }; sub real { }";
        let r = clean_report(src);
        assert_eq!(r.functions.len(), 1);
        assert_eq!(r.functions[0].name, "real");
        // A stub with a message is still a stub.
        let r = report(
            "role R { method f { ... \"TODO\" }; method g { ??? }; method h { !!! \"x\" } }",
        );
        assert!(r.functions.is_empty(), "{:?}", r.functions);
    }

    #[test]
    fn whatever_return_is_not_a_stub() {
        let src = "sub range-end(--> Whatever) { * }
                   sub end-val() returns Whatever { * }
                   sub stub { * }";
        let r = clean_report(src);
        assert_eq!(score(&r, "range-end"), (0, 1));
        assert_eq!(score(&r, "end-val"), (0, 1));
        assert_eq!(r.functions.len(), 2);
    }

    #[test]
    fn grammar_candidate_names_keep_their_key() {
        let src = "class A { method val { 42 }; method val:sym<a> { self.val } }";
        assert_eq!(scores(src, "val:sym<a>"), (0, 1));
        let src = "class A { method val:a { 1 }; method val:sym(\"b\") { 1 } }";
        assert_eq!(scores(src, "val:a"), (0, 1));
        assert_eq!(scores(src, "val:sym<b>"), (0, 1));
    }

    #[test]
    fn closures_are_units() {
        let r = report("sub f(@a) { @a.map: -> $v { $v > 1 ?? $v !! 0 } }");
        assert_eq!(find(&r.functions, "f").unwrap().cognitive, 0);
        assert_eq!(find(&r.functions, "<block>").unwrap().cognitive, 1);
        // A returned pointy block is a unit; a bare block statement is not.
        let r = clean_report("sub make-checker { -> $x { $x ?? 1 !! 0 } }");
        assert_eq!(score(&r, "make-checker"), (0, 1));
        assert_eq!(score(&r, "<block>"), (1, 2));
        assert_eq!(scores("my $s = sub { -> { 3 } };", "<block>"), (0, 1));
        assert_eq!(scores("sub f { { 1 ?? 2 !! 3 } }", "f"), (1, 2));
        assert_eq!(
            scores("sub f(@a) { for @a -> $x { $x ?? 1 !! 0 } }", "f"),
            (3, 3)
        );
    }

    #[test]
    fn grouped_blocks_are_values() {
        let r = clean_report(
            "sub f(@a) { my &f = ({ 1 }); my @h = [ { 2 } ]; @a.sort(:by({ $_ ?? 1 !! 0 })) }",
        );
        assert_eq!(score(&r, "f"), (0, 1));
        assert_eq!(r.functions[0].children.len(), 3);
    }

    #[test]
    fn whenever_is_a_callback() {
        let src = "sub k($s) { react { whenever $s -> $v { say $v if $v } } }";
        let r = clean_report(src);
        assert_eq!(score(&r, "k"), (0, 1));
        assert_eq!(score(&r, "<block>"), (1, 2));
    }

    #[test]
    fn pointy_for_body_is_transparent() {
        let r = clean_report("sub pf(@a) { -> $x { say $x if $x } for @a }");
        assert_eq!(score(&r, "pf"), (3, 3));
        assert!(r.functions[0].children.is_empty());
    }

    #[test]
    fn modifier_pointy_block_runs_unless_given() {
        assert_eq!(
            scores("sub f($x) { -> $v { say $v if $v } with $x }", "f"),
            (3, 3)
        );
        let given = report("sub f($x) { -> $v { say $v if $v } given $x }");
        assert_eq!(given.functions[0].children.len(), 1);
    }

    #[test]
    fn interpolation_runs_in_place() {
        let r = clean_report(r#"sub render($n) { $n ?? "{ render($n) }" !! "" }"#);
        assert_eq!(score(&r, "render"), (2, 2));
        assert!(r.functions[0].children.is_empty());
        let src = r#"sub words($n) {
    say qq[{ $n ?? 1 !! 0 }];
    say Q:c[{ $n ?? 1 !! 0 }];
    say qq:to/END/;
    { $n ?? 1 !! 0 }
    END
}"#;
        assert_eq!(scores(src, "words"), (3, 4));
    }

    #[test]
    fn regex_literal_code_runs_in_place() {
        let src = r#"my regex r { \d+ { say $/ ?? 1 !! 0 } }; sub f($s) { $s ~~ / (\d+) { say $0 ?? 1 !! 0 } <?{ $0 > 1 && $0 < 9 }> / }"#;
        let r = clean_report(src);
        assert_eq!(score(&r, "f"), (2, 3));
        assert_eq!(score(&r, "r"), (1, 2));
        assert_eq!(r.functions.len(), 2);
        assert!(r.functions.iter().all(|f| f.children.is_empty()));
    }

    #[test]
    fn regex_declarations_with_code_are_units() {
        let src = "grammar G {
            token t:sym<a> { \\d+ { if $/ { 1 } } <?{ $/ > 1 && $/ < 5 }> }
            rule q($n) { <x($n || 1)> }
            regex v { :my $x = 1 // 2; a }
            token act { \\d+ { make 1 } }
            token plain { \\d+ || <alpha> }
            token sync { <a> {} <b($<a>)> }
            proto token p {*}
        }";
        let r = clean_report(src);
        assert_eq!(score(&r, "t:sym<a>"), (2, 3));
        assert_eq!(score(&r, "q"), (1, 2));
        assert_eq!(score(&r, "v"), (1, 2));
        assert_eq!(score(&r, "act"), (0, 1));
        let units: Vec<_> = r
            .functions
            .iter()
            .map(|f| (f.kind.as_str(), f.line))
            .collect();
        assert_eq!(
            units,
            [("token", 2), ("rule", 3), ("regex", 4), ("token", 5)]
        );
        assert!(r.functions.iter().all(|f| f.children.is_empty()));
        let r = clean_report("my $a = token { x { 1 if 2 } }");
        assert_eq!(score(&r, "<anon>"), (1, 2));
    }

    #[test]
    fn regex_assertion_and_range_run_in_place() {
        let r = clean_report(
            "sub pattern($x) { $x ~~ / <{ $x ?? 'a' !! 'b' }> / }
             sub repeat-count($x) { $x ~~ / a ** { $x ?? 1 !! 2 } / }",
        );
        for name in ["pattern", "repeat-count"] {
            assert_eq!(score(&r, name), (1, 2));
        }
        assert!(r.functions.iter().all(|f| f.children.is_empty()));
    }

    // Branches, switches and handlers.

    #[test]
    fn if_elsif_else_scores_flat() {
        let src = "sub f($x, $y) { if $x { 1 } elsif $y { 2 } else { 3 } }";
        assert_eq!(scores(src, "f"), (3, 3));
    }

    #[test]
    fn long_elsif_chain_scores_flat() {
        let src = format!(
            "sub f($x) {{ if $x {{ }} {} }}",
            "elsif $x { } ".repeat(2000)
        );
        assert_eq!(scores(&src, "f"), (2001, 2002));
    }

    #[test]
    fn with_orwith_without_are_branches() {
        let src = "sub f($x, $y) { with $y { .say } orwith $x { 1 } else { 2 }; say 1 without $y }";
        assert_eq!(scores(src, "f"), (4, 4));
    }

    #[test]
    fn ternary_and_null_guard() {
        // `.?` adds a path (cyclomatic) but no cognitive point.
        let src = "sub f($x) { my $t = $x ?? 1 !! 2; $x.?foo }";
        assert_eq!(scores(src, "f"), (1, 3));
    }

    #[test]
    fn sonar_get_words_is_1() {
        let src = r#"
sub get-words($number) {
    given $number {
        when 1 { "one" }
        when 2 { "a couple" }
        default { "lots" }
    }
}
"#;
        assert_eq!(scores(src, "get-words"), (1, 3));
    }

    #[test]
    fn when_arms_of_any_block_are_one_switch() {
        let arms = "when 1 { 1 }; when 2 { 2 }; default { 3 }";
        // Same scores as with an explicit `given` in the loop.
        for body in [arms.to_string(), format!("given $_ {{ {arms} }}")] {
            let src = format!("sub f(@a) {{ for @a {{ {body} }} }}");
            assert_eq!(scores(&src, "f"), (3, 4), "{src}");
        }
        assert_eq!(scores(&format!("sub f($_) {{ {arms} }}"), "f"), (1, 3));
        let map = format!("sub f(@a) {{ @a.map({{ {arms} }}) }}");
        assert_eq!(scores(&map, "f"), (0, 1));
        assert_eq!(scores(&map, "<block>"), (1, 3));
        assert_eq!(
            scores("sub f(@a) { for @a { .say when 1; .note when 2 } }", "f"),
            (3, 4)
        );
        // Module-level code has no base cyclomatic point.
        let r = clean_report(arms);
        assert_eq!((r.cognitive, r.cyclomatic), (1, 2));
    }

    #[test]
    fn statements_beside_when_arms_score_at_block_level() {
        // Each `if` is +1, not nested in the switch (+1).
        let src = "sub f($_) { if $a { 1 }; when 1 { 1 }; if $b { 2 }; when 2 { 2 } }";
        assert_eq!(scores(&format!("my ($a, $b); {src}"), "f"), (3, 5));
        // A lone `default` always runs.
        assert_eq!(scores("sub f($_) { default { 1 if $_ } }", "f"), (1, 2));
        // Each `when` belongs to its own modifier's loop, not to one switch.
        assert_eq!(
            scores("sub f(@a) { .say when 1 for @a; .note when 2 for @a }", "f"),
            (6, 5)
        );
    }

    #[test]
    fn given_modifier_is_a_switch() {
        let src = "sub g($x) { { when 1 { .say }; when 2 { .note } } given $x }
                   sub h($x) { { .say when 1; .note when 2 } given $x }";
        let r = clean_report(src);
        for name in ["g", "h"] {
            assert_eq!(score(&r, name), (1, 3));
        }
        // A `when` modifier directly in a `given` is one of its arms.
        assert_eq!(
            scores("sub topic($x) { given $x { .say when 1 } }", "topic"),
            (1, 2)
        );
    }

    #[test]
    fn given_without_arms_is_transparent() {
        assert_eq!(
            scores("sub show($x) { given $x { .say if .defined } }", "show"),
            (1, 2)
        );
        assert_eq!(
            scores(
                "sub show($x) { given $x { default { .say if .defined } } }",
                "show"
            ),
            (1, 2)
        );
    }

    #[test]
    fn given_visits_signature() {
        let src = "sub f($x) { given $x -> $v where { $_ > 0 && $_ < 10 } { default { 1 } } }";
        assert_eq!(scores(src, "<block>"), (1, 2));
    }

    #[test]
    fn given_scores_other_statements_at_its_own_level() {
        let src = r#"sub f($x) { given $x { if $_ < 0 { say "n" }; when 1 { say "one" }; default { say "o" } } }"#;
        assert_eq!(scores(src, "f"), (2, 3));
        // The same with a `given` modifier, also in parentheses.
        let block = r#"{ if $_ < 0 { say "n" }; when 1 { say "one" } }"#;
        assert_eq!(
            scores(&format!("sub f($x) {{ {block} given $x }}"), "f"),
            (2, 3)
        );
        assert_eq!(
            scores(&format!("sub f($x) {{ my $y = ({block} given $x) }}"), "f"),
            (2, 3)
        );
    }

    #[test]
    fn when_pointy_block_is_the_arm_body() {
        let r = clean_report("sub f($x) { given $x { when Int -> $v = $_ { say $v if $v } } }");
        assert_eq!(score(&r, "f"), (3, 3));
        assert_eq!(r.functions[0].children.len(), 0);
    }

    #[test]
    fn catch_clauses() {
        let src = "sub f {\n  try {\n    die 'x';\n    CATCH {\n      when X::AdHoc { 1 }\n      default { 2 }\n    }\n  }\n}";
        assert_eq!(scores(src, "f").0, 2);
    }

    #[test]
    fn modifier_when_is_a_handler() {
        assert_eq!(
            scores("sub b { CATCH { .note when X::AdHoc } }", "b"),
            (1, 2)
        );
        assert_eq!(
            scores("sub ctl { CONTROL { .note when CX::Warn } }", "ctl"),
            (1, 2)
        );
        let src = "sub handler($s) { react { whenever $s { QUIT { .note when X::AdHoc } } } }";
        assert_eq!(scores(src, "<block>"), (1, 2));
    }

    #[test]
    fn quit_counts_default_as_a_handler() {
        let src = "sub quit-test($s) { supply { whenever $s { QUIT { when X::AdHoc { .note if .message }; default { .rethrow } } } } }";
        assert_eq!(scores(src, "<block>"), (4, 4));
    }

    // Loops and jumps.

    #[test]
    fn loops() {
        let src = "sub f($x, $y) { while $x { last }; until $y { last }; loop (my $i = 0; $i < 3; $i++) { }; repeat { } while $x; .say for 1..3 }";
        assert_eq!(scores(src, "f"), (5, 6));
    }

    #[test]
    fn sonar_sum_of_primes_is_7() {
        let src = r#"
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
"#;
        assert_eq!(scores(src, "sum-of-primes"), (7, 4));
    }

    #[test]
    fn jumps_require_labels() {
        let src = "use v6.e.PREVIEW; sub a(@a) { for @a -> $x { next $x * 2 if $x } }; sub b(@a) { OUTER: for @a { OUTER.next; OUTER.last } }";
        let r = clean_report(src);
        assert_eq!(score(&r, "a"), (3, 3));
        assert_eq!(score(&r, "b"), (3, 2));
    }

    #[test]
    fn parenthesized_loop_control_calls_can_recurse() {
        for name in ["next", "last", "redo"] {
            let src = format!("sub {name}($n) {{ {name}($n - 1) if $n }}");
            assert_eq!(scores(&src, name), (2, 2));
        }
        assert_eq!(
            scores("sub f(@a) { L: for @a { next L; next(L); L.next } }", "f"),
            (4, 2)
        );
    }

    #[test]
    fn goto_scores_arguments_and_only_jumps_to_labels() {
        let src = "sub goto($x) { $x }
                   sub run($x) { goto($x && $x ?? 1 !! 2) }
                   sub jump(@a) { L: for @a { goto(L) } }";
        let r = clean_report(src);
        assert_eq!(score(&r, "run"), (2, 3));
        assert_eq!(score(&r, "jump"), (2, 2));
    }

    // Logical operators.

    #[test]
    fn logical_runs_fold() {
        // `&&` run + `||` = 2; `//` = 1; `andthen` + `orelse` = 2.
        let src = "sub f($x, $y) { my $z = $x && $y && $x || $y; my $d = $x // 0; my $a = $x andthen $y orelse 5 }";
        assert_eq!(scores(src, "f").0, 5);
    }

    #[test]
    fn parentheses_preserve_logical_runs() {
        assert_eq!(scores("sub f($a,$b,$c) { $a && ($b && $c) }", "f"), (1, 3));
        assert_eq!(
            scores("sub f($a,$b,$c) { (($a && $b)) && $c }", "f"),
            (1, 3)
        );
        assert_eq!(scores("sub f($a,$b,$c) { $a && ($b || $c) }", "f"), (2, 3));
    }

    #[test]
    fn assignment_forms_are_transparent() {
        let src = "sub f($x) { my $d = $x; $d //= 3; $d ||= 4 }";
        assert_eq!(scores(src, "f"), (0, 1));
    }

    #[test]
    fn xor_is_transparent() {
        assert_eq!(scores("sub f($a, $b) { ($a ^^ $b) xor $a }", "f"), (0, 1));
    }

    #[test]
    fn regex_alternation_is_transparent() {
        let src = "sub f($s) { $s ~~ / \\d+ || <alpha> / }";
        assert_eq!(scores(src, "f"), (0, 1));
    }

    // Null guards.

    #[test]
    fn topic_null_guard() {
        assert_eq!(scores("sub f { .?foo }", "f"), (0, 2));
        assert_eq!(scores("sub f { .foo }", "f"), (0, 1));
    }

    #[test]
    fn hyper_null_guard() {
        assert_eq!(
            scores("my @o; my &b = { @o>>.?not_here }; b();", "<block>"),
            (0, 2)
        );
    }

    // Recursion and calls.

    #[test]
    fn recursion_respects_call_kind() {
        let src = "sub parse($x) { $x.parse }; class A { method say { say 1 }; method wc { (1,2).map(*.wc) }; method elems { (1,2).elems } }";
        let r = clean_report(src);
        for name in ["parse", "say", "wc"] {
            assert_eq!(score(&r, name), (0, 1));
        }
        assert_eq!(score(&r, "elems"), (1, 1));
    }

    #[test]
    fn recursion_via_method_and_samewith() {
        let src = "class Foo {\n  method bar($k) { $k > 1 ?? self.bar($k - 1) !! 0 }\n  multi method baz(Int $i) { samewith($i.Str) }\n}";
        let r = report(src);
        assert_eq!(find(&r.functions, "bar").unwrap().cognitive, 2);
        assert_eq!(find(&r.functions, "baz").unwrap().cognitive, 1);
    }

    #[test]
    fn redispatch_is_not_recursion() {
        for call in ["callsame", "callwith($x)", "nextsame", "nextwith($x)"] {
            let src = format!("multi sub f(Int $x) {{ {call} }}");
            assert_eq!(scores(&src, "f"), (0, 1), "{call}");
        }
    }

    #[test]
    fn multi_recursion_is_by_name() {
        let src = "class Point { multi method new($x,$y) { self.new(:$x, :$y) } }";
        assert_eq!(scores(src, "new"), (1, 1));
    }

    #[test]
    fn qualified_method_is_not_recursion() {
        let src = "class NewFromMu { has $.x; method new($a) { self.Mu::new(:x($a)) } }";
        assert_eq!(scores(src, "new"), (0, 1));
    }

    #[test]
    fn qualified_calls_and_accessors() {
        let src = "our sub i($n) { OUR::i($n) }; sub load($f) { YAML::load($f) }; class K { method v2 { $.v2 } }";
        let r = clean_report(src);
        assert_eq!(score(&r, "i"), (1, 1));
        assert_eq!(score(&r, "load"), (0, 1));
        assert_eq!(score(&r, "v2"), (1, 1));
    }

    #[test]
    fn our_code_variable_recursion() {
        assert_eq!(scores("our sub beta { &OUR::beta() }", "beta"), (1, 1));
        assert_eq!(scores("sub beta { &Other::beta() }", "beta"), (0, 1));
    }

    #[test]
    fn private_method_recursion() {
        let src = "class A { method !f($n) { self!f($n - 1) if $n } }";
        assert_eq!(scores(src, "!f"), (2, 2));
        // A public method calling the private one of the same name, and back,
        // is not recursion.
        let r = clean_report(
            "class A { method !f { 1 }; method f { self!f }; method !g { self.g }; method g { 1 } }",
        );
        assert_eq!(score(&r, "f"), (0, 1));
        assert_eq!(score(&r, "!g"), (0, 1));
    }

    #[test]
    fn quoted_method_recursion() {
        let src = r#"class Foo { method f($n) { $n ?? self."f"($n - 1) !! 0 } }"#;
        assert_eq!(scores(src, "f"), (2, 2));
        let src = r#"class Foo { method f($name) { self."$name"(); self."f$name"() } }"#;
        assert_eq!(scores(src, "f"), (0, 1));
    }

    #[test]
    fn operator_recursion_uses_full_name() {
        let src = "sub infix:<⊕>($a,$b) { infix:<+>($a,$b) }; sub infix:<⊗>($a,$b) { $a ⊗ $b }; sub postfix:<‼>($n) { $n‼ }";
        let r = clean_report(src);
        assert_eq!(score(&r, "infix:<⊕>"), (0, 1));
        assert_eq!(score(&r, "infix:<⊗>"), (1, 1));
        assert_eq!(score(&r, "postfix:<‼>"), (1, 1));
    }

    #[test]
    fn routine_variable_recursion() {
        let src = "sub fibonacci($n) { $n < 2 ?? 1 !! &?ROUTINE($n - 2) + &?ROUTINE($n - 1) }";
        assert_eq!(scores(src, "fibonacci"), (3, 2));
        assert_eq!(scores("sub f { &?ROUTINE }", "f"), (0, 1));
    }

    #[test]
    fn lexical_code_recursion() {
        assert_eq!(scores("sub f($n) { $n ?? &f($n - 1) !! 0 }", "f"), (2, 2));
        assert_eq!(scores("sub f($f) { &f; $f() }", "f"), (0, 1));
    }

    #[test]
    fn code_as_method_recursion() {
        assert_eq!(
            scores("sub f($n) { $n ?? ($n - 1).&f() !! 0 }", "f"),
            (2, 2)
        );
        assert_eq!(scores("sub f($n) { $n.&?ROUTINE() }", "f"), (1, 1));
    }

    #[test]
    fn block_recursion_uses_block_identity() {
        for (call, expected) in [
            ("samewith($_)", 0),
            ("&?ROUTINE($_)", 0),
            ("&?BLOCK($_)", 1),
        ] {
            let src = format!("multi sub walk(@a) {{ @a.map({{ {call} }}) }}");
            assert_eq!(scores(&src, "<block>"), (expected, 1));
        }
    }

    // Parsing and robustness.

    #[test]
    fn deep_nesting_is_analyzed() {
        let n = 200;
        let src = format!("sub f($x) {{{}1{}}}", "if $x {".repeat(n), "}".repeat(n));
        let expected = (n * (n + 1) / 2) as u32;
        assert_eq!(scores(&src, "f").0, expected);
    }

    // On wasm32 mutsu does not measure the stack for the passes over a chain's
    // tree and refuses chains of about 1,000 terms and up.
    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn long_infix_chains_are_scored() {
        for (op, cyclomatic) in [(" + ", 1), (" ~ ", 1), (" && ", 20_000)] {
            let src = format!(
                "sub f($a) {{ my $x = {}; }}\nsub g {{ 1 }}\n",
                vec!["$a"; 20_000].join(op)
            );
            let r = clean_report(&src);
            assert_eq!(score(&r, "f").1, cyclomatic, "{op}");
            assert_eq!(score(&r, "g"), (0, 1));
        }
    }

    #[test]
    fn comment_and_pod_tables_preserve_routines() {
        for table in [
            "# +------+------+------+------+------+\n".repeat(250),
            format!(
                "=begin pod\n{}=end pod\n",
                "+-----+-----+-----+-----+\n".repeat(300)
            ),
        ] {
            let r = clean_report(&format!(
                "sub f($x) {{ $x ?? 1 !! 0 }}\n{table}sub g {{ 1 }}\n"
            ));
            assert_eq!(score(&r, "f"), (1, 2));
            assert_eq!(score(&r, "g"), (0, 1));
        }
    }

    #[test]
    fn pod_config_is_not_code() {
        let r = clean_report("=begin table :k1{2, 4}\nfoo\n=end table\n");
        assert!(r.functions.is_empty(), "{:?}", r.functions);
    }

    #[test]
    fn attribute_default_scores_once() {
        // mutsu also keeps the default in an implicit `will build` trait.
        let attr = clean_report("class A { has $.x = $*FOO // 42; }");
        let var = report("my $x = $*FOO // 42;");
        assert_eq!(
            (attr.cognitive, attr.cyclomatic),
            (var.cognitive, var.cyclomatic)
        );
    }

    #[test]
    fn non_ascii_variable_name_in_a_string_is_scored() {
        let r = clean_report("sub f($名) { say \"$名\" if $名 }");
        assert_eq!((r.cognitive, r.cyclomatic), (1, 2));
    }

    #[test]
    fn direct_to_ir_after_analyze_source_still_parses() {
        let source = "sub f($x) { if $x { say 1 } }";
        let report = analyze_source(Path::new("t.raku"), source);
        assert!(report.parse_errors.is_empty(), "{:?}", report.parse_errors);
        let (nodes, errors) = to_ir(Path::new("t.raku"), source);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(!nodes.is_empty());
    }

    // Spawns a thread, which WebAssembly does not have.
    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn direct_to_ir_leaves_the_stack_guard_unarmed() {
        std::thread::spawn(|| {
            let (_, errors) = to_ir(Path::new("t.raku"), "sub f { 1 }");
            assert!(errors.is_empty(), "{errors:?}");
            assert!(!mutsu_syntax::native_stack::stack_floor_armed());
        })
        .join()
        .unwrap();
    }
}

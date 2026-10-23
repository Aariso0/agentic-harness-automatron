//Purpose: The "brain" that allows an AI agent to find specific nodes based on multiple conditions.
//Architecture:
//  Abstract Syntax Tree (AST): Represents queries as a recursive Rust enum.
//  Heap-Allocated Branches: Logical operators use Box<Query> to allocate nested conditions safely.
//  Trait-Bound Evaluation: `.matches()` evaluates against any `UiNode`, so the engine does
//  not know whether it is searching a test fixture or a live D-Bus application.
//  A hand-written parser turns the CSS-like selector string into a `Selector` plan.

use backend_trait::UiNode;

/// Represents a structured search query that the AI can execute against the UI tree.
#[derive(Debug, Clone, PartialEq)]
pub enum Query {
    /// Matches exactly the node's unique ID.
    IdEquals(String),

    /// Matches the UI role (e.g., "button", "window", "text_field").
    RoleEquals(String),

    /// Matches if the node's name equals the given string exactly.
    NameEquals(String),

    /// Matches if the node's name contains the given substring (case-insensitive).
    NameContains(String),

    /// Matches if the node's name starts with the given prefix (case-insensitive).
    NameStartsWith(String),

    /// Matches if the node's name ends with the given suffix (case-insensitive).
    NameEndsWith(String),

    /// A logical AND operator combining two sub-queries.
    And(Box<Query>, Box<Query>),

    /// A logical OR operator combining two sub-queries.
    Or(Box<Query>, Box<Query>),
}

impl Query {
    /// A helper method to easily chain AND conditions without writing `Box::new()` manually.
    pub fn and(self, other: Query) -> Self {
        Query::And(Box::new(self), Box::new(other))
    }

    /// A helper method to easily chain OR conditions.
    pub fn or(self, other: Query) -> Self {
        Query::Or(Box::new(self), Box::new(other))
    }

    /// Evaluates this query against any OS node that implements `UiNode`.
    pub fn matches<N: UiNode>(&self, node: &N) -> bool {
        self.matches_parts(&node.id(), &node.role(), node.name().as_deref())
    }

    /// Evaluates this query against detached parts.
    pub fn matches_parts(&self, id: &str, role: &str, name: Option<&str>) -> bool {
        match self {
            Query::IdEquals(target) => id == target,
            Query::RoleEquals(target) => normalize_role(role) == normalize_role(target),
            Query::NameEquals(target) => name.map(|n| n == target).unwrap_or(false),
            Query::NameContains(target) => name
                .map(|n| n.to_lowercase().contains(&target.to_lowercase()))
                .unwrap_or(false),
            Query::NameStartsWith(target) => name
                .map(|n| n.to_lowercase().starts_with(&target.to_lowercase()))
                .unwrap_or(false),
            Query::NameEndsWith(target) => name
                .map(|n| n.to_lowercase().ends_with(&target.to_lowercase()))
                .unwrap_or(false),
            Query::And(left, right) => {
                left.matches_parts(id, role, name) && right.matches_parts(id, role, name)
            }
            Query::Or(left, right) => {
                left.matches_parts(id, role, name) || right.matches_parts(id, role, name)
            }
        }
    }
}

/// Normalizes a role spelling so `text field`, `text-field`, and `text_field`
/// are the same query token. The normalized wire vocabulary is snake_case.
fn normalize_role(role: &str) -> String {
    role.trim().to_lowercase().replace([' ', '-'], "_")
}

/// How one compound selector relates to the previous one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combinator {
    /// `a > b` — direct child.
    Child,
    /// `a b` — any descendant.
    Descendant,
}

/// A compiled selector: a chain of compound queries plus an optional `:nth`.
#[derive(Debug, Clone, PartialEq)]
pub struct Selector {
    /// One compound per step, left to right.
    pub steps: Vec<Query>,
    /// Relation between `steps[i]` and `steps[i+1]`; length is `steps.len() - 1`.
    pub relations: Vec<Combinator>,
    /// 1-indexed final-match selection (`button:nth(2)`).
    pub nth: Option<usize>,
}

impl Selector {
    /// True when `index` should be reported after applying `:nth`.
    pub fn accepts_index(&self, index: usize) -> bool {
        match self.nth {
            Some(n) => index + 1 == n,
            None => true,
        }
    }
}

/// A syntax error with the source span and a display excerpt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// `[offset, length]` into the query string.
    pub span: [u32; 2],
    /// A short excerpt for display.
    pub near: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "invalid selector at {}..{} near {:?}",
            self.span[0],
            self.span[0] + self.span[1],
            self.near
        )
    }
}

impl std::error::Error for ParseError {}

/// Parses a CSS-like selector into a [`Selector`].
///
/// Supported forms:
///
/// ```text
/// button
/// button[name='OK']
/// text_field[name^='Search']
/// text_field[name*='email']
/// text_field[name$='Login']
/// group > button
/// window button
/// button:nth(2)
/// ```
pub fn parse(input: &str) -> Result<Selector, ParseError> {
    let mut parser = Parser::new(input);
    let selector = parser.parse_selector()?;
    parser.skip_ws();
    if parser.pos != parser.input.len() {
        return Err(parser.error_here("unexpected trailing characters"));
    }
    Ok(selector)
}

struct Parser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
    }

    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) -> bool {
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.bump();
        }
        self.pos > start
    }

    fn error_here(&self, message: &str) -> ParseError {
        let start = self.pos.min(self.input.len());
        let near: String = self.input[start..].chars().take(16).collect::<String>();
        ParseError {
            span: [start as u32, near.len() as u32],
            near: if message.is_empty() {
                near
            } else {
                format!("{message}: {near}")
            },
        }
    }

    fn error_at(&self, start: usize, message: &str) -> ParseError {
        let near: String = self.input[start..].chars().take(16).collect();
        ParseError {
            span: [start as u32, (self.pos.saturating_sub(start)).max(1) as u32],
            near: format!("{message}: {near}"),
        }
    }

    fn parse_selector(&mut self) -> Result<Selector, ParseError> {
        let mut steps = Vec::new();
        let mut relations = Vec::new();
        let mut nth = None;

        let (query, step_nth) = self.parse_compound()?;
        steps.push(query);
        if let Some(n) = step_nth {
            nth = Some(n);
        }

        loop {
            let had_ws = self.skip_ws();
            match self.peek() {
                None => break,
                Some('>') => {
                    self.bump();
                    self.skip_ws();
                    let (query, step_nth) = self.parse_compound()?;
                    if step_nth.is_some() {
                        return Err(
                            self.error_here(":nth() is only supported on the final compound")
                        );
                    }
                    relations.push(Combinator::Child);
                    steps.push(query);
                }
                Some(_) if had_ws => {
                    let (query, step_nth) = self.parse_compound()?;
                    if step_nth.is_some() {
                        return Err(
                            self.error_here(":nth() is only supported on the final compound")
                        );
                    }
                    relations.push(Combinator::Descendant);
                    steps.push(query);
                }
                Some(_) => {
                    return Err(self.error_here("expected '>' or whitespace between selectors"))
                }
            }
        }

        if steps.is_empty() {
            return Err(self.error_here("empty selector"));
        }
        if relations.len() + 1 != steps.len() {
            return Err(self.error_here("incomplete selector chain"));
        }

        Ok(Selector {
            steps,
            relations,
            nth,
        })
    }

    fn parse_compound(&mut self) -> Result<(Query, Option<usize>), ParseError> {
        self.skip_ws();
        let mut query: Option<Query> = None;
        let mut saw_any = false;

        // Optional leading role (or `*`).
        if let Some(ch) = self.peek() {
            if ch == '*' {
                self.bump();
                saw_any = true;
            } else if is_ident_start(ch) {
                let role = self.parse_ident()?;
                query = Some(Query::RoleEquals(role));
                saw_any = true;
            }
        }

        // Zero or more attribute predicates. Trailing whitespace is left for
        // the selector parser: `window button` is a descendant chain, not a
        // compound that happens to have a space before its attributes.
        loop {
            let before = self.pos;
            self.skip_ws();
            if self.peek() != Some('[') {
                self.pos = before;
                break;
            }
            let attr = self.parse_attribute()?;
            query = Some(match query {
                Some(existing) => existing.and(attr),
                None => attr,
            });
            saw_any = true;
        }

        // Optional :nth(n).
        let mut nth = None;
        let before_nth = self.pos;
        self.skip_ws();
        if self.peek() == Some(':') {
            let start = self.pos;
            self.bump();
            let word = self.parse_ident()?;
            if word != "nth" {
                return Err(self.error_at(start, "unknown pseudo-class"));
            }
            self.skip_ws();
            if self.bump() != Some('(') {
                return Err(self.error_here("expected '(' after :nth"));
            }
            self.skip_ws();
            let digits_start = self.pos;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.bump();
            }
            if digits_start == self.pos {
                return Err(self.error_here("expected a 1-indexed number in :nth()"));
            }
            let n: usize = self.input[digits_start..self.pos]
                .parse()
                .map_err(|_| self.error_here("invalid :nth() number"))?;
            self.skip_ws();
            if self.bump() != Some(')') {
                return Err(self.error_here("expected ')' after :nth()"));
            }
            if n == 0 {
                return Err(self.error_at(digits_start, ":nth() is 1-indexed"));
            }
            nth = Some(n);
            saw_any = true;
        } else {
            // Leave trailing whitespace for the selector parser.
            self.pos = before_nth;
        }

        match query {
            Some(query) if saw_any => Ok((query, nth)),
            _ => Err(self.error_here("expected a role or [attribute] selector")),
        }
    }

    fn parse_attribute(&mut self) -> Result<Query, ParseError> {
        let start = self.pos;
        if self.bump() != Some('[') {
            return Err(self.error_here("expected '['"));
        }
        self.skip_ws();
        let name = self.parse_ident()?;
        self.skip_ws();

        let op = match (self.peek(), self.input[self.pos..].chars().nth(1)) {
            (Some('^'), Some('=')) => {
                self.bump();
                self.bump();
                "^="
            }
            (Some('*'), Some('=')) => {
                self.bump();
                self.bump();
                "*="
            }
            (Some('$'), Some('=')) => {
                self.bump();
                self.bump();
                "$="
            }
            (Some('='), _) => {
                self.bump();
                "="
            }
            _ => return Err(self.error_here("expected one of '=', '^=', '*=', '$='")),
        };

        self.skip_ws();
        let value = self.parse_string()?;
        self.skip_ws();
        if self.bump() != Some(']') {
            return Err(self.error_here("expected ']'"));
        }

        let query = match (name.as_str(), op) {
            ("id", "=") => Query::IdEquals(value),
            ("name", "=") => Query::NameEquals(value),
            ("name", "^=") => Query::NameStartsWith(value),
            ("name", "*=") => Query::NameContains(value),
            ("name", "$=") => Query::NameEndsWith(value),
            (other, _) => {
                return Err(self.error_at(
                    start,
                    &format!("unsupported attribute {other:?} (expected 'id' or 'name')"),
                ))
            }
        };
        Ok(query)
    }

    fn parse_ident(&mut self) -> Result<String, ParseError> {
        let start = self.pos;
        match self.peek() {
            Some(ch) if is_ident_start(ch) => {
                self.bump();
            }
            _ => return Err(self.error_here("expected an identifier")),
        }
        while matches!(self.peek(), Some(ch) if is_ident_continue(ch)) {
            self.bump();
        }
        Ok(self.input[start..self.pos].to_string())
    }

    fn parse_string(&mut self) -> Result<String, ParseError> {
        let quote = match self.peek() {
            Some(c @ ('\'' | '"')) => {
                self.bump();
                c
            }
            _ => return Err(self.error_here("expected a quoted string")),
        };
        let start = self.pos;
        let mut value = String::new();
        loop {
            match self.bump() {
                None => return Err(self.error_at(start, "unterminated string")),
                Some('\\') => match self.bump() {
                    Some('n') => value.push('\n'),
                    Some('t') => value.push('\t'),
                    Some(c) => value.push(c),
                    None => return Err(self.error_at(start, "unterminated escape")),
                },
                Some(c) if c == quote => break,
                Some(c) => value.push(c),
            }
        }
        Ok(value)
    }
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'
}

#[cfg(test)]
mod tests {
    use super::*;
    use backend_trait::NodeSnapshot;

    fn node(id: &str, role: &str, name: Option<&str>) -> NodeSnapshot {
        NodeSnapshot {
            id: id.to_string(),
            role: role.to_string(),
            name: name.map(str::to_string),
            bounds: None,
            enabled: None,
            focused: None,
            checked: None,
            selected: None,
            expanded: None,
            visible: None,
        }
    }

    #[test]
    fn parses_plain_role() {
        let sel = parse("button").unwrap();
        assert_eq!(sel.steps.len(), 1);
        assert_eq!(sel.steps[0], Query::RoleEquals("button".to_string()));
        assert!(sel.relations.is_empty());
    }

    #[test]
    fn parses_exact_name() {
        let sel = parse("button[name='OK']").unwrap();
        assert!(sel.steps[0].matches_parts("x", "button", Some("OK")));
        assert!(!sel.steps[0].matches_parts("x", "button", Some("OK!")));
    }

    #[test]
    fn parses_prefix_contains_suffix() {
        let prefix = parse("text_field[name^='Search']").unwrap();
        assert!(prefix.steps[0].matches_parts("x", "text_field", Some("Search box")));

        let contains = parse("text_field[name*='mail']").unwrap();
        assert!(contains.steps[0].matches_parts("x", "text_field", Some("Email address")));

        let suffix = parse("text_field[name$='Login']").unwrap();
        assert!(suffix.steps[0].matches_parts("x", "text_field", Some("Please Login")));
    }

    #[test]
    fn parses_child_and_descendant_combinators() {
        let child = parse("group > button").unwrap();
        assert_eq!(child.steps.len(), 2);
        assert_eq!(child.relations, vec![Combinator::Child]);

        let desc = parse("window button").unwrap();
        assert_eq!(desc.relations, vec![Combinator::Descendant]);
    }

    #[test]
    fn parses_nth() {
        let sel = parse("button:nth(2)").unwrap();
        assert_eq!(sel.nth, Some(2));
        assert!(!sel.accepts_index(0));
        assert!(sel.accepts_index(1));
    }

    #[test]
    fn id_selector_is_supported() {
        let sel = parse("[id='save']").unwrap();
        assert!(sel.steps[0].matches_parts("save", "button", Some("Save")));
    }

    #[test]
    fn role_spelling_is_normalized() {
        // "text field" is two compounds by the grammar, so this is a descendant
        // chain rather than a single role. The normalized spelling is what
        // matters for the hyphen/underscore forms:
        let compounds = parse("text field").unwrap();
        assert_eq!(compounds.steps.len(), 2);

        let sel = parse("text-field").unwrap();
        assert!(sel.steps[0].matches_parts("x", "text_field", None));
    }

    #[test]
    fn rejects_unterminated_string() {
        assert!(parse("button[name='OK]").is_err());
    }

    #[test]
    fn rejects_unknown_attribute() {
        assert!(parse("button[foo='bar']").is_err());
    }

    #[test]
    fn rejects_zero_nth() {
        assert!(parse("button:nth(0)").is_err());
    }

    #[test]
    fn query_matches_trait_objects() {
        let n = node("save", "button", Some("Save"));
        assert!(parse("button[name='Save']").unwrap().steps[0].matches(&n));
    }
}

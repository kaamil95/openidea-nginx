use openidea_plugin::diagnostics::{DiagnosticsProvider, Document};
use openidea_plugin::syntax::{
    Fold, FoldKind, Highlight, Symbol, SymbolKind, SyntaxProvider, Token,
};
use openidea_plugin::{
    Diagnostic, Error, Invocation, Plugin, Position, Range, Severity, register_plugin,
};

#[derive(Default)]
struct Nginx;

impl Plugin for Nginx {
    fn run_command(
        &mut self,
        id: &str,
        _: &Invocation,
        _: Option<&str>,
    ) -> Result<Option<String>, Error> {
        Err(Error::NotFound(id.into()))
    }
}

#[derive(Default)]
struct Analysis {
    tokens: Vec<Token>,
    blocks: Vec<Symbol>,
    folds: Vec<Fold>,
    errors: Vec<Diagnostic>,
}

// Cursor indices for syntax are bytes; diagnostics use UTF-16 columns.
struct Cursor<'a> {
    source: &'a str,
    byte: usize,
    pos: Position,
}

impl Cursor<'_> {
    fn peek(&self) -> Option<char> {
        self.source[self.byte..].chars().next()
    }
    fn next(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.byte += ch.len_utf8();
        if ch == '\n' {
            self.pos.line += 1;
            self.pos.character = 0;
        } else {
            self.pos.character += ch.len_utf16() as u32;
        }
        Some(ch)
    }
}

impl Analysis {
    fn error(&mut self, at: Position, end: Position, message: &str) {
        self.errors.push(Diagnostic::new(
            Range::new(at, end),
            Severity::Error,
            message,
        ));
    }
    fn token(&mut self, start: usize, end: usize, kind: Highlight) {
        self.tokens.push(Token {
            range: start..end,
            kind,
        });
    }
}

fn analyze(source: &str) -> Analysis {
    let mut result = Analysis::default();
    let mut c = Cursor {
        source,
        byte: 0,
        pos: Position::new(0, 0),
    };
    let mut header: Option<(usize, usize)> = None;
    let mut stack: Vec<(usize, Position)> = Vec::new();
    while let Some(ch) = c.peek() {
        let start = c.byte;
        let pos = c.pos;
        if ch.is_whitespace() {
            c.next();
            continue;
        }
        if ch == '#' {
            while c.peek().is_some_and(|v| v != '\n') {
                c.next();
            }
            result.token(start, c.byte, Highlight::Comment);
            continue;
        }
        if matches!(ch, '{' | '}' | ';') {
            c.next();
            result.token(start, c.byte, Highlight::Punctuation);
            match ch {
                '{' => {
                    let (first, name_end) = header.take().unwrap_or((start, start));
                    if first == start {
                        result.error(pos, c.pos, "Expected a directive before '{'");
                    }
                    let index = result.blocks.len();
                    result.blocks.push(Symbol {
                        name: source[first..start]
                            .split_whitespace()
                            .take(16)
                            .collect::<Vec<_>>()
                            .join(" "),
                        detail: None,
                        kind: SymbolKind::Namespace,
                        range: first..source.len(),
                        name_range: first..name_end,
                        parent: stack.last().map(|s| s.0),
                    });
                    stack.push((index, pos));
                }
                '}' => {
                    if header.take().is_some() {
                        result.error(pos, c.pos, "Expected ';' before '}'");
                    }
                    if let Some((idx, open)) = stack.pop() {
                        result.blocks[idx].range.end = c.byte;
                        if open.line < pos.line {
                            result.folds.push(Fold {
                                start_line: open.line,
                                end_line: pos.line,
                                kind: FoldKind::Region,
                            });
                        }
                    } else {
                        result.error(pos, c.pos, "Unexpected closing brace");
                    }
                }
                _ => {
                    header = None;
                }
            }
            continue;
        }
        let mut quote = None;
        let mut braced_var = false;
        while let Some(v) = c.peek() {
            if v == '\\' {
                c.next();
                c.next();
                continue;
            }
            if let Some(q) = quote {
                c.next();
                if v == q {
                    quote = None;
                }
                continue;
            }
            if v == '"' || v == '\'' {
                quote = Some(v);
                c.next();
                continue;
            }
            if c.source[c.byte..].starts_with("${") {
                c.next();
                c.next();
                braced_var = true;
                continue;
            }
            if braced_var && v == '}' {
                c.next();
                braced_var = false;
                continue;
            }
            if v.is_whitespace() || matches!(v, ';' | '{') {
                break;
            }
            // A closing brace within an unquoted NGINX word is literal.
            c.next();
        }
        if quote.is_some() {
            result.error(pos, c.pos, "Unterminated quoted argument");
        }
        let kind = if header.is_none() {
            header = Some((start, c.byte));
            Highlight::Keyword
        } else if ch == '$' {
            Highlight::Variable
        } else if ch == '"' || ch == '\'' {
            Highlight::String
        } else if source[start..c.byte].bytes().all(|b| b.is_ascii_digit()) {
            Highlight::Number
        } else {
            Highlight::Atom
        };
        result.token(start, c.byte, kind);
    }
    if header.is_some() {
        result.error(c.pos, c.pos, "Expected ';' or '{' at end of file");
    }
    for (_, pos) in stack {
        result.error(
            pos,
            Position::new(pos.line, pos.character + 1),
            "Unclosed configuration block",
        );
    }
    result
}

impl SyntaxProvider for Nginx {
    fn highlights(&mut self, _: &str, text: &str) -> Vec<Token> {
        analyze(text).tokens
    }
    fn outline(&mut self, _: &str, text: &str) -> Vec<Symbol> {
        analyze(text).blocks
    }
    fn folding(&mut self, _: &str, text: &str) -> Vec<Fold> {
        analyze(text).folds
    }
}
impl DiagnosticsProvider for Nginx {
    fn diagnostics(&mut self, doc: &Document) -> Vec<Diagnostic> {
        analyze(&doc.text).errors
    }
}
register_plugin!(Nginx, syntax, diagnostics);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_routes() {
        let a = analyze("server {\nlocation /maps {\n proxy_pass http://tiles/${uri}; # }\n}\n}");
        assert!(a.errors.is_empty());
        assert_eq!(a.blocks[1].name, "location /maps");
        assert_eq!(a.blocks[1].parent, Some(0));
        assert_eq!(a.folds.len(), 2);
    }
    #[test]
    fn literal_delimiters() {
        assert!(
            analyze(r#"set $x "中文;}"; set $y x\;y; include conf.d/*.conf;"#)
                .errors
                .is_empty()
        );
    }
    #[test]
    fn incomplete_documents() {
        assert_eq!(analyze("server {\n listen 80\n}").errors.len(), 1);
        assert_eq!(analyze("} server {").errors.len(), 2);
        assert!(!analyze("set $a '").errors.is_empty());
        assert_eq!(
            analyze("# 🦀\n}").errors[0].range.start,
            Position::new(1, 0)
        );
    }
    #[test]
    fn external_fixture_when_supplied() {
        let Some(path) = std::env::var_os("NGINX_TEST_CONFIG") else {
            return;
        };
        let text = std::fs::read_to_string(path).unwrap();
        let result = analyze(&text);
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert!(!result.blocks.is_empty());
        assert!(!result.folds.is_empty());
    }
}

//! Parsing entry point shared by the firewall, the rewriter and the fingerprint.

use sqlparser::ast::Statement;
use sqlparser::dialect::Dialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::{Location, Token, TokenWithLocation, Tokenizer};

/// Parses SQL like [`Parser::parse_sql`], and also accepts `>= ALL (SELECT …)`,
/// `> ANY (SELECT …)` and `= SOME (SELECT …)`.
///
/// sqlparser 0.44 reads the content of `ALL (…)` as a plain expression, so a bare subquery there is
/// a syntax error while `ALL ((SELECT …))` is not. The extra parentheses are added to the tokens,
/// so the subquery is in the AST and goes through the same table checks as any other one.
pub(crate) fn parse_sql(dialect: &dyn Dialect, sql: &str) -> Result<Vec<Statement>, ParserError> {
    let tokens = Tokenizer::new(dialect, sql).tokenize_with_location()?;
    Parser::new(dialect)
        .with_tokens_with_locations(wrap_quantified_subqueries(&tokens))
        .parse_statements()
}

fn wrap_quantified_subqueries(tokens: &[TokenWithLocation]) -> Vec<TokenWithLocation> {
    let mut out: Vec<TokenWithLocation> = Vec::with_capacity(tokens.len() + 4);
    // One entry per open parenthesis: whether an extra one was added after it.
    let mut open: Vec<bool> = Vec::new();
    let significant: Vec<usize> = (0..tokens.len())
        .filter(|&i| !matches!(tokens[i].token, Token::Whitespace(_)))
        .collect();
    let mut position = 0;

    for (index, current) in tokens.iter().enumerate() {
        if significant.get(position) != Some(&index) {
            out.push(current.clone());
            continue;
        }
        let at = |offset: isize| {
            position
                .checked_add_signed(offset)
                .and_then(|p| significant.get(p))
                .map(|&i| &tokens[i].token)
        };
        match &current.token {
            // SOME is the standard synonym of ANY, which sqlparser does not know.
            token
                if is_word(Some(token), &[Keyword::SOME])
                    && is_comparison(at(-1))
                    && at(1) == Some(&Token::LParen) =>
            {
                out.push(located(Token::make_keyword("ANY"), current.location));
            }
            Token::LParen => {
                let wrap = is_word(at(-1), &[Keyword::ALL, Keyword::ANY, Keyword::SOME])
                    && is_comparison(at(-2))
                    && is_word(at(1), &[Keyword::SELECT]);
                out.push(current.clone());
                if wrap {
                    out.push(current.clone());
                }
                open.push(wrap);
            }
            Token::RParen => {
                if open.pop().unwrap_or(false) {
                    out.push(current.clone());
                }
                out.push(current.clone());
            }
            _ => out.push(current.clone()),
        }
        position += 1;
    }
    out
}

fn located(token: Token, location: Location) -> TokenWithLocation {
    TokenWithLocation { token, location }
}

fn is_word(token: Option<&Token>, keywords: &[Keyword]) -> bool {
    matches!(token, Some(Token::Word(w)) if w.quote_style.is_none() && keywords.contains(&w.keyword))
}

fn is_comparison(token: Option<&Token>) -> bool {
    matches!(
        token,
        Some(Token::Eq | Token::Neq | Token::Lt | Token::Gt | Token::LtEq | Token::GtEq)
    )
}

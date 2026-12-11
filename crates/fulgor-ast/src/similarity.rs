//! Token-level normalisation used to spot submissions that are copies of each other.
//!
//! Two queries get the same key when they differ only in whitespace, comments,
//! letter case, trailing semicolons, string literal values, or the names chosen
//! for aliases (`FROM KHACHHANG K` vs `FROM KHACHHANG KH`, `AS SoLuong` vs `AS SL`).

use fulgor_core::Dialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Tokenizer, Whitespace, Word};
use std::collections::{HashMap, HashSet};

use crate::firewall::get_parser_dialect;

/// Normalised form of a submission plus a short hash of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimilarityKey {
    pub normalized: String,
    pub fingerprint: u64,
}

/// Normalise `sql` so that cosmetic edits do not hide a copied solution.
pub fn similarity_key(sql: &str, dialect: Dialect) -> SimilarityKey {
    let normalized = normalize_for_similarity(sql, dialect);
    let fingerprint = xxhash_rust::xxh3::xxh3_64(normalized.as_bytes());
    SimilarityKey {
        normalized,
        fingerprint,
    }
}

fn is_identifier(w: &Word) -> bool {
    w.quote_style.is_some() || w.keyword == Keyword::NoKeyword
}

fn is_string_literal(t: &Token) -> bool {
    matches!(
        t,
        Token::SingleQuotedString(_)
            | Token::DoubleQuotedString(_)
            | Token::NationalStringLiteral(_)
            | Token::EscapedStringLiteral(_)
            | Token::RawStringLiteral(_)
            | Token::DollarQuotedString(_)
            | Token::SingleQuotedByteStringLiteral(_)
            | Token::DoubleQuotedByteStringLiteral(_)
            | Token::HexStringLiteral(_)
    )
}

/// Tokens and comments of one query, used to compare submissions.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SqlShape {
    /// Normalised tokens: upper case, string literals as `?`, aliases as `#1`, `#2`, ...
    pub tokens: Vec<String>,
    /// Comment texts in order, trimmed, lower case, inner whitespace collapsed.
    pub comments: Vec<String>,
}

fn clean_comment(text: &str) -> Option<String> {
    let c = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    (!c.is_empty()).then_some(c)
}

pub fn normalize_for_similarity(sql: &str, dialect: Dialect) -> String {
    sql_shape(sql, dialect).tokens.join(" ")
}

/// Jaccard similarity of token 3-grams, from 0.0 (nothing shared) to 1.0 (same).
pub fn shingle_similarity(a: &[String], b: &[String]) -> f64 {
    if a == b {
        return 1.0;
    }
    const K: usize = 3;
    if a.len() < K || b.len() < K {
        return 0.0;
    }
    let grams = |t: &[String]| -> HashSet<String> { t.windows(K).map(|w| w.join(" ")).collect() };
    let (ga, gb) = (grams(a), grams(b));
    let shared = ga.intersection(&gb).count();
    let union = ga.len() + gb.len() - shared;
    if union == 0 {
        0.0
    } else {
        shared as f64 / union as f64
    }
}

pub fn sql_shape(sql: &str, dialect: Dialect) -> SqlShape {
    let parser_dialect = get_parser_dialect(dialect);
    let tokens = match Tokenizer::new(&*parser_dialect, sql).tokenize() {
        Ok(t) => t,
        Err(_) => {
            return SqlShape {
                tokens: sql.split_whitespace().map(str::to_uppercase).collect(),
                comments: sql
                    .lines()
                    .filter_map(|l| l.trim().strip_prefix("--"))
                    .filter_map(clean_comment)
                    .collect(),
            }
        }
    };

    let comments: Vec<String> = tokens
        .iter()
        .filter_map(|t| match t {
            Token::Whitespace(Whitespace::SingleLineComment { comment, .. }) => {
                clean_comment(comment)
            }
            Token::Whitespace(Whitespace::MultiLineComment(c)) => clean_comment(c),
            _ => None,
        })
        .collect();

    let significant: Vec<Token> = tokens
        .into_iter()
        .filter(|t| !matches!(t, Token::Whitespace(_) | Token::SemiColon | Token::EOF))
        .collect();

    // Pass 1: decide which identifiers are aliases.
    // `qualifiers` are table aliases (`K` in `K.MAKH`); `defined` are names introduced
    // after AS or right after another name, which also covers derived-table columns.
    let mut qualifiers: HashSet<String> = HashSet::new();
    let mut defined: HashSet<String> = HashSet::new();
    for (i, tok) in significant.iter().enumerate() {
        let Token::Word(w) = tok else { continue };
        if !is_identifier(w) {
            continue;
        }
        let upper = w.value.to_uppercase();
        let next = significant.get(i + 1);
        let prev = i.checked_sub(1).and_then(|p| significant.get(p));
        let used_as_qualifier = matches!(next, Some(Token::Period));
        let after_as = matches!(prev, Some(Token::Word(p)) if p.keyword == Keyword::AS && p.quote_style.is_none());
        let after_name = match prev {
            Some(Token::Word(p)) => is_identifier(p),
            Some(Token::RParen) => true,
            _ => false,
        };
        let after_period = matches!(prev, Some(Token::Period));
        if after_period {
            continue;
        }
        if used_as_qualifier {
            qualifiers.insert(upper.clone());
        }
        if after_as || after_name {
            defined.insert(upper);
        }
    }

    // Pass 2: emit tokens, renaming aliases in order of first appearance.
    let mut renamed: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<String> = Vec::with_capacity(significant.len());
    for (i, tok) in significant.iter().enumerate() {
        let after_period = i > 0 && matches!(significant[i - 1], Token::Period);
        let text = match tok {
            Token::Word(w) => {
                let upper = w.value.to_uppercase();
                let rename = if after_period {
                    // `X.STT`: a column named in a CTE or derived table.
                    defined.contains(&upper) && !qualifiers.contains(&upper)
                } else {
                    qualifiers.contains(&upper) || defined.contains(&upper)
                };
                if is_identifier(w) && rename {
                    let next_id = renamed.len() + 1;
                    let n = *renamed.entry(upper).or_insert(next_id);
                    format!("#{n}")
                } else {
                    upper
                }
            }
            t if is_string_literal(t) => "?".to_string(),
            other => other.to_string(),
        };
        out.push(text);
    }
    SqlShape {
        tokens: out,
        comments,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(sql: &str) -> String {
        normalize_for_similarity(sql, Dialect::Mssql)
    }

    #[test]
    fn ignores_whitespace_case_comments_and_semicolon() {
        let a = "SELECT MAKH, HOTEN FROM KHACHHANG WHERE NGDK < '01/01/2007';";
        let b = "-- cau 1\nselect makh ,  hoten\n  from KhachHang\n/* loc */ where ngdk<'1/1/2007'";
        assert_eq!(key(a), key(b));
    }

    #[test]
    fn ignores_alias_names() {
        let a = "SELECT K.MAKH, COUNT(*) AS SoLuong FROM KHACHHANG K JOIN HOADON H ON K.MAKH = H.MAKH GROUP BY K.MAKH";
        let b = "SELECT kh.MAKH, COUNT(*) AS SL FROM KHACHHANG kh JOIN HOADON hd ON kh.MAKH = hd.MAKH GROUP BY kh.MAKH";
        assert_eq!(key(a), key(b));
    }

    #[test]
    fn alias_without_as_and_derived_table() {
        let a = "SELECT T.MAKH FROM (SELECT MAKH FROM HOADON) T";
        let b = "SELECT X.MAKH FROM (SELECT MAKH FROM HOADON) AS X";
        // AS is kept, so these differ, but the alias name itself does not matter.
        let c = "SELECT Y.MAKH FROM (SELECT MAKH FROM HOADON) Y";
        assert_eq!(key(a), key(c));
        assert_ne!(key(a), key(b));
    }

    #[test]
    fn renamed_cte_column_matches() {
        let a = "WITH XEP AS (SELECT MAHV, ROW_NUMBER() OVER (ORDER BY LANTHI DESC) AS STT FROM KETQUATHI) \
                 SELECT X.MAHV FROM XEP X WHERE X.STT = 1";
        let b = "with XEP as (select mahv, row_number() over (order by lanthi desc) as thutu from ketquathi) \
                 select y.mahv from XEP y where y.thutu = 1";
        assert_eq!(key(a), key(b));
    }

    #[test]
    fn different_logic_stays_different() {
        let a = "SELECT MAKH FROM HOADON WHERE TRIGIA > 10000";
        let b = "SELECT MAKH FROM HOADON WHERE TRIGIA >= 10000";
        let c = "SELECT MAKH FROM HOADON WHERE TRIGIA > 20000";
        assert_ne!(key(a), key(b));
        assert_ne!(key(a), key(c));
    }

    #[test]
    fn column_names_are_not_treated_as_aliases() {
        let a = "SELECT MAKH FROM HOADON";
        let b = "SELECT SOHD FROM HOADON";
        assert_ne!(key(a), key(b));
    }

    #[test]
    fn shape_keeps_comments_and_similarity_tracks_overlap() {
        let a = sql_shape(
            "-- Lay lan thi  CUOI\nSELECT A.X FROM T A /* het */",
            Dialect::Mssql,
        );
        assert_eq!(
            a.comments,
            vec!["lay lan thi cuoi".to_string(), "het".to_string()]
        );
        let b = sql_shape("SELECT B.X FROM T B", Dialect::Mssql);
        assert_eq!(shingle_similarity(&a.tokens, &b.tokens), 1.0);
        let c = sql_shape("SELECT X FROM T WHERE Y > 1 ORDER BY X", Dialect::Mssql);
        let d = sql_shape(
            "SELECT X FROM T WHERE Y > 1 ORDER BY X DESC",
            Dialect::Mssql,
        );
        let e = sql_shape("SELECT COUNT(*) FROM U GROUP BY Z", Dialect::Mssql);
        let near = shingle_similarity(&c.tokens, &d.tokens);
        assert!(near > 0.7 && near < 1.0, "{near}");
        assert!(shingle_similarity(&c.tokens, &e.tokens) < 0.2);
    }

    #[test]
    fn fingerprint_matches_for_equal_keys() {
        let a = similarity_key("select 1", Dialect::Mssql);
        let b = similarity_key("SELECT   1 ;", Dialect::Mssql);
        assert_eq!(a, b);
    }
}

use std::collections::{HashMap, HashSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Max {
    One(u8),
    Many(char),
}

impl fmt::Display for Max {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::One(n) => write!(f, "{n}"),
            Self::Many(c) => write!(f, "{c}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub min: u8,
    pub max: Max,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErAttr {
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub key: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub multi: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub derived: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErEntity {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub weak: bool,
    pub attrs: Vec<ErAttr>,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErEnd {
    pub entity: String,
    pub card: Card,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErRel {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub identifying: bool,
    pub ends: Vec<ErEnd>,
    pub attrs: Vec<ErAttr>,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErModel {
    pub entities: Vec<ErEntity>,
    pub rels: Vec<ErRel>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ErParseError {
    pub message: String,
    pub line: usize,
}

impl fmt::Display for ErParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for ErParseError {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErCheck {
    pub ok: bool,
    pub message: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErGrade {
    pub checks: Vec<ErCheck>,
    pub passed: usize,
    pub total: usize,
}

fn alts(name: &str) -> impl Iterator<Item = &str> {
    name.split('|').map(str::trim).filter(|s| !s.is_empty())
}
fn display_name(name: &str) -> &str {
    alts(name).next().unwrap_or("")
}
fn norm(name: &str) -> String {
    name.replace(['đ', 'Đ'], "d")
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_uppercase)
        .filter(char::is_ascii_alphanumeric)
        .collect()
}
fn same_name(key: &str, student: &str) -> bool {
    let names: Vec<_> = alts(student).map(norm).filter(|s| !s.is_empty()).collect();
    alts(key).any(|s| names.contains(&norm(s)))
}
fn error(line: usize, message: String) -> ErParseError {
    ErParseError { line, message }
}
fn bad_name(name: &str) -> bool {
    name.contains([',', ';', ':', '(', ')', '{', '}', '*', '/'])
}

fn parse_attrs(text: &str, line: usize) -> Result<Vec<ErAttr>, ErParseError> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    text.split(',')
        .map(|raw| {
            let mut t = raw.trim();
            let key = t.ends_with('*');
            if key {
                t = t[..t.len() - 1].trim();
            }
            let derived = t.starts_with('/');
            if derived {
                t = t[1..].trim();
            }
            let multi = t.starts_with('{') && t.ends_with('}');
            if multi {
                t = t[1..t.len() - 1].trim();
            }
            if t.is_empty() {
                return Err(error(
                    line,
                    format!(
                        "Thuộc tính rỗng trong \"{}\"",
                        if raw.trim().is_empty() {
                            text.trim()
                        } else {
                            raw.trim()
                        }
                    ),
                ));
            }
            if bad_name(t) {
                return Err(error(line, format!("Tên thuộc tính không hợp lệ: \"{t}\"")));
            }
            Ok(ErAttr {
                name: t.to_owned(),
                key,
                multi,
                derived,
            })
        })
        .collect()
}

fn take_keyword<'a>(s: &'a str, keyword: &str) -> Option<&'a str> {
    let (word, rest) = s.split_once(char::is_whitespace)?;
    if word.eq_ignore_ascii_case(keyword) {
        Some(rest.trim_start())
    } else {
        None
    }
}

struct PendingRel {
    line: usize,
    name: String,
    identifying: bool,
    ends: Vec<(String, Card)>,
    attrs: Vec<ErAttr>,
}

pub fn parse_er(text: &str) -> Result<ErModel, ErParseError> {
    let mut entities = Vec::new();
    let mut pending = Vec::new();
    for (i, raw) in text.split('\n').enumerate() {
        let line = i + 1;
        let cut = raw
            .char_indices()
            .find_map(|(idx, c)| {
                if (c == '#' || raw[idx..].starts_with("--"))
                    && (idx == 0
                        || raw[..idx]
                            .chars()
                            .next_back()
                            .is_some_and(char::is_whitespace))
                {
                    Some(idx)
                } else {
                    None
                }
            })
            .unwrap_or(raw.len());
        let src = raw[..cut].trim();
        if src.is_empty() {
            continue;
        }
        let (weak, entity_src) =
            if let Some(s) = take_keyword(src, "weak").or_else(|| take_keyword(src, "yeu")) {
                (true, s)
            } else {
                (false, src)
            };
        if let Some(body) =
            take_keyword(entity_src, "entity").or_else(|| take_keyword(entity_src, "thucthe"))
        {
            let (name, attrs) = body.split_once(':').unwrap_or((body, ""));
            let name = name.trim();
            if name.is_empty() {
                return Err(error(
                    line,
                    "Dòng phải bắt đầu bằng ENTITY, WEAK ENTITY, REL hoặc IDENTIFYING REL".into(),
                ));
            }
            if bad_name(name) {
                return Err(error(
                    line,
                    format!("Tên thực thể không hợp lệ: \"{name}\""),
                ));
            }
            entities.push(ErEntity {
                id: format!("e{}", entities.len() + 1),
                name: name.to_owned(),
                weak,
                attrs: parse_attrs(attrs, line)?,
                x: 0.0,
                y: 0.0,
            });
            continue;
        }
        let (identifying, rel_src) = if let Some(s) =
            take_keyword(src, "identifying").or_else(|| take_keyword(src, "dinhdanh"))
        {
            (true, s)
        } else {
            (false, src)
        };
        if let Some(body) = take_keyword(rel_src, "rel").or_else(|| take_keyword(rel_src, "mkh")) {
            if let Some((name, rest)) = body.split_once(':') {
                let name = name.trim();
                if !name.is_empty() {
                    if bad_name(name) {
                        return Err(error(
                            line,
                            format!("Tên mối kết hợp không hợp lệ: \"{name}\""),
                        ));
                    }
                    let mut parts = rest.split(';');
                    let ends_part = parts.next().unwrap_or("");
                    let attrs = parts.next().unwrap_or("");
                    let mut chunks = Vec::new();
                    let mut start = 0;
                    for (idx, c) in ends_part.char_indices() {
                        if c == ','
                            && !ends_part[idx + 1..]
                                .split('(')
                                .next()
                                .unwrap_or("")
                                .contains(')')
                        {
                            chunks.push(&ends_part[start..idx]);
                            start = idx + 1;
                        }
                    }
                    chunks.push(&ends_part[start..]);
                    let mut ends = Vec::new();
                    for chunk in chunks {
                        let e = chunk.trim();
                        let invalid = || {
                            error(line, format!("Không hiểu \"{e}\". Viết dạng THUCTHE(min,max), ví dụ KHOA(1,n)"))
                        };
                        let (entity, cards) = e.split_once('(').ok_or_else(invalid)?;
                        let cards = cards.strip_suffix(')').ok_or_else(invalid)?;
                        let (min, max) = cards.split_once(',').ok_or_else(invalid)?;
                        let entity = entity.trim();
                        if entity.is_empty() || entity.contains(['(', ')', ',', ';']) {
                            return Err(invalid());
                        }
                        let min = match min.trim() {
                            "0" => 0,
                            "1" => 1,
                            _ => return Err(invalid()),
                        };
                        let max = match max.trim() {
                            "1" => Max::One(1),
                            "n" | "N" | "*" => Max::Many('n'),
                            _ => return Err(invalid()),
                        };
                        ends.push((entity.to_owned(), Card { min, max }));
                    }
                    if ends.len() < 2 {
                        return Err(error(line, "Mối kết hợp cần ít nhất hai nhánh".into()));
                    }
                    pending.push(PendingRel {
                        line,
                        name: name.to_owned(),
                        identifying,
                        ends,
                        attrs: parse_attrs(attrs, line)?,
                    });
                    continue;
                }
            }
        }
        return Err(error(
            line,
            "Dòng phải bắt đầu bằng ENTITY, WEAK ENTITY, REL hoặc IDENTIFYING REL".into(),
        ));
    }
    let cols = ((entities.len() as f64).sqrt().ceil() as usize).max(2);
    for (i, entity) in entities.iter_mut().enumerate() {
        entity.x = (180 + (i % cols) * 420) as f64;
        entity.y = (150 + (i / cols) * 330) as f64;
    }
    let mut rels = Vec::new();
    let mut placed: Vec<(f64, f64)> = Vec::new();
    for r in pending {
        let mut ends = Vec::new();
        for (name, card) in r.ends {
            let entity = entities
                .iter()
                .find(|e| alts(&e.name).any(|a| norm(a) == norm(&name)))
                .ok_or_else(|| {
                    error(
                        r.line,
                        format!(
                            "Mối kết hợp {} nhắc tới thực thể {} chưa khai báo",
                            r.name, name
                        ),
                    )
                })?;
            ends.push(ErEnd {
                entity: entity.id.clone(),
                card,
            });
        }
        let points: Vec<_> = ends
            .iter()
            .filter_map(|end| entities.iter().find(|e| e.id == end.entity))
            .collect();
        let mut x = points.iter().map(|p| p.x).sum::<f64>() / points.len().max(1) as f64;
        let mut y = points.iter().map(|p| p.y).sum::<f64>() / points.len().max(1) as f64;
        if points.len() > 1 && points.iter().all(|p| p.id == points[0].id) {
            x += 150.0;
            y += 110.0;
        }
        while placed
            .iter()
            .any(|p| (p.0 - x).abs() < 150.0 && (p.1 - y).abs() < 130.0)
            || entities
                .iter()
                .any(|e| (e.x - x).abs() < 140.0 && (e.y - y).abs() < 90.0)
        {
            y += 65.0;
        }
        placed.push((x, y));
        rels.push(ErRel {
            id: format!("r{}", rels.len() + 1),
            name: r.name,
            identifying: r.identifying,
            ends,
            attrs: r.attrs,
            x,
            y,
        });
    }
    Ok(ErModel { entities, rels })
}

fn check(ok: bool, message: String) -> ErCheck {
    ErCheck { ok, message }
}
fn attr_check(label: &str, key: &[ErAttr], student: &[ErAttr], include_keys: bool) -> ErCheck {
    let mut problems = Vec::new();
    let mut used = HashSet::new();
    for ka in key.iter().filter(|a| include_keys || !a.key) {
        if let Some((i, sa)) = student
            .iter()
            .enumerate()
            .find(|(i, s)| !used.contains(i) && same_name(&ka.name, &s.name))
        {
            used.insert(i);
            if ka.multi != sa.multi {
                problems.push(format!(
                    "{} {} là thuộc tính đa trị",
                    sa.name,
                    if ka.multi { "phải" } else { "không phải" }
                ));
            }
            if ka.derived != sa.derived {
                problems.push(format!(
                    "{} {} là thuộc tính dẫn xuất",
                    sa.name,
                    if ka.derived {
                        "phải"
                    } else {
                        "không phải"
                    }
                ));
            }
        } else {
            problems.push(format!("thiếu {}", display_name(&ka.name)));
        }
    }
    let extra: Vec<_> = student
        .iter()
        .enumerate()
        .filter(|(i, s)| {
            !used.contains(i)
                && (include_keys || !s.key)
                && !key
                    .iter()
                    .any(|k| !include_keys && k.key && same_name(&k.name, &s.name))
        })
        .map(|(_, s)| {
            if s.name.is_empty() {
                "(chưa đặt tên)"
            } else {
                &s.name
            }
        })
        .collect();
    if !extra.is_empty() {
        problems.push(format!("thừa {}", extra.join(", ")));
    }
    let prefix = format!("Thuộc tính của {label}");
    check(
        problems.is_empty(),
        if problems.is_empty() {
            prefix
        } else {
            format!("{prefix}: {}", problems.join("; "))
        },
    )
}

// Assign each end to the earliest matching end that preserves the maximum card score.
fn match_ends(key: &[ErEnd], student: &[ErEnd]) -> Option<(usize, Vec<usize>)> {
    if key.len() != student.len() {
        return None;
    }
    fn score(key: &[ErEnd], student: &[ErEnd], available: &[usize]) -> Option<usize> {
        let mut remaining = available.to_vec();
        let mut good = 0;
        for k in key {
            if let Some(pos) = remaining
                .iter()
                .position(|&i| student[i].entity == k.entity && student[i].card == k.card)
            {
                remaining.remove(pos);
                good += 1;
            }
        }
        let mut unmatched = HashMap::<&str, usize>::new();
        for k in key {
            *unmatched.entry(&k.entity).or_default() += 1;
        }
        for &i in available {
            let count = unmatched.get_mut(student[i].entity.as_str())?;
            if *count == 0 {
                return None;
            }
            *count -= 1;
        }
        Some(good)
    }
    let mut available: Vec<_> = (0..student.len()).collect();
    let good = score(key, student, &available)?;
    let mut target = good;
    let mut pairs = Vec::with_capacity(key.len());
    for (i, k) in key.iter().enumerate() {
        let pos = available.iter().enumerate().find_map(|(pos, &idx)| {
            if student[idx].entity != k.entity {
                return None;
            }
            let mut rest = available.clone();
            rest.remove(pos);
            let matched = usize::from(student[idx].card == k.card);
            if score(&key[i + 1..], student, &rest).is_some_and(|s| s + matched == target) {
                Some((pos, idx, matched))
            } else {
                None
            }
        })?;
        available.remove(pos.0);
        pairs.push(pos.1);
        target -= pos.2;
    }
    Some((good, pairs))
}

pub fn validate_er(model: &ErModel) -> bool {
    let mut names = HashSet::new();
    for entity in &model.entities {
        let name = norm(&entity.name);
        if name.is_empty() || !names.insert(name) {
            return false;
        }
        let mut attributes = HashSet::new();
        for attribute in &entity.attrs {
            let name = norm(&attribute.name);
            if name.is_empty() || !attributes.insert(name) {
                return false;
            }
        }
    }
    model.rels.iter().all(|rel| {
        !norm(&rel.name).is_empty()
            && rel.ends.len() >= 2
            && rel
                .ends
                .iter()
                .all(|end| model.entities.iter().any(|entity| entity.id == end.entity))
    })
}

pub fn grade_er(student: &ErModel, key: &ErModel) -> ErGrade {
    let mut checks = Vec::new();
    let mut mapping = HashMap::new();
    let mut used_e = HashSet::new();
    for ke in &key.entities {
        let kn = display_name(&ke.name);
        let Some(se) = student
            .entities
            .iter()
            .find(|s| !used_e.contains(&s.id) && same_name(&ke.name, &s.name))
        else {
            checks.push(check(false, format!("Thiếu thực thể {kn}")));
            continue;
        };
        used_e.insert(&se.id);
        mapping.insert(&ke.id, se);
        checks.push(check(true, format!("Thực thể {kn}")));
        if ke.weak || se.weak {
            let ok = ke.weak == se.weak;
            checks.push(check(
                ok,
                if ok {
                    format!("{kn} là thực thể yếu")
                } else {
                    format!(
                        "{kn} {} thực thể yếu",
                        if ke.weak {
                            "phải là"
                        } else {
                            "không phải là"
                        }
                    )
                },
            ));
        }
        let kk: Vec<_> = ke.attrs.iter().filter(|a| a.key).collect();
        let sk: Vec<_> = se.attrs.iter().filter(|a| a.key).collect();
        let ok = kk.len() == sk.len()
            && kk
                .iter()
                .all(|k| sk.iter().any(|s| same_name(&k.name, &s.name)));
        let label = if ke.weak {
            "Khoá bộ phận"
        } else {
            "Khoá"
        };
        let names = sk
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        checks.push(check(
            ok,
            if ok {
                format!("{label} của {kn}")
            } else {
                format!(
                    "{label} của {kn} chưa đúng (bạn chọn: {})",
                    if names.is_empty() {
                        "chưa có"
                    } else {
                        &names
                    }
                )
            },
        ));
        checks.push(attr_check(kn, &ke.attrs, &se.attrs, false));
    }
    for se in &student.entities {
        if !used_e.contains(&se.id) {
            checks.push(check(
                false,
                format!(
                    "Thực thể thừa: {}",
                    if se.name.is_empty() {
                        "(chưa đặt tên)"
                    } else {
                        &se.name
                    }
                ),
            ));
        }
    }
    let student_name = |id: &str| {
        student
            .entities
            .iter()
            .find(|e| e.id == id)
            .map_or("?", |e| display_name(&e.name))
    };
    let mut used_r = HashSet::new();
    for kr in &key.rels {
        let kn = display_name(&kr.name);
        let between = kr
            .ends
            .iter()
            .map(|e| {
                key.entities
                    .iter()
                    .find(|x| x.id == e.entity)
                    .map_or("?", |x| display_name(&x.name))
            })
            .collect::<Vec<_>>()
            .join(" – ");
        let mapped: Vec<_> = kr
            .ends
            .iter()
            .map(|e| ErEnd {
                entity: mapping
                    .get(&e.entity)
                    .map_or_else(String::new, |s| s.id.clone()),
                card: e.card,
            })
            .collect();
        if mapped.iter().any(|e| e.entity.is_empty()) {
            checks.push(check(
                false,
                format!("Chưa có mối kết hợp {kn} ({between}) vì thiếu thực thể"),
            ));
            continue;
        }
        let mut candidates = Vec::new();
        for sr in &student.rels {
            if !used_r.contains(&sr.id) {
                if let Some((good, pairs)) = match_ends(&mapped, &sr.ends) {
                    candidates.push((sr, good, pairs));
                }
            }
        }
        let chosen = candidates
            .iter()
            .find(|(sr, _, _)| same_name(&kr.name, &sr.name))
            .or_else(|| {
                candidates.iter().reduce(|best, candidate| {
                    if candidate.1 > best.1 {
                        candidate
                    } else {
                        best
                    }
                })
            });
        let Some((sr, _, pairs)) = chosen else {
            checks.push(check(
                false,
                format!("Thiếu mối kết hợp {kn} giữa {between}"),
            ));
            continue;
        };
        used_r.insert(&sr.id);
        let suffix = if same_name(&kr.name, &sr.name) {
            String::new()
        } else {
            format!(" (bạn đặt tên {})", sr.name)
        };
        checks.push(check(
            true,
            format!("Mối kết hợp {kn} giữa {between}{suffix}"),
        ));
        let wrong: Vec<_> = mapped
            .iter()
            .zip(pairs)
            .filter_map(|(k, &idx)| {
                let s = &sr.ends[idx];
                (k.card != s.card).then(|| {
                    format!(
                        "{} ({},{})",
                        student_name(&s.entity),
                        s.card.min,
                        s.card.max
                    )
                })
            })
            .collect();
        checks.push(check(
            wrong.is_empty(),
            if wrong.is_empty() {
                format!("Bản số trong {kn}")
            } else {
                format!("Bản số trong {kn} chưa đúng ở nhánh {}", wrong.join(", "))
            },
        ));
        if kr.identifying || sr.identifying {
            let ok = kr.identifying == sr.identifying;
            checks.push(check(
                ok,
                if ok {
                    format!("{kn} là mối kết hợp định danh")
                } else {
                    format!(
                        "{kn} {} mối kết hợp định danh",
                        if kr.identifying {
                            "phải là"
                        } else {
                            "không phải là"
                        }
                    )
                },
            ));
        }
        if !kr.attrs.is_empty() || !sr.attrs.is_empty() {
            checks.push(attr_check(
                &format!("mối kết hợp {kn}"),
                &kr.attrs,
                &sr.attrs,
                true,
            ));
        }
    }
    for sr in &student.rels {
        if !used_r.contains(&sr.id) {
            let names = sr
                .ends
                .iter()
                .map(|e| student_name(&e.entity))
                .collect::<Vec<_>>()
                .join(" – ");
            checks.push(check(
                false,
                format!(
                    "Mối kết hợp thừa: {} ({names})",
                    if sr.name.is_empty() {
                        "(chưa đặt tên)"
                    } else {
                        &sr.name
                    }
                ),
            ));
        }
    }
    let passed = checks.iter().filter(|c| c.ok).count();
    let total = checks.len();
    ErGrade {
        checks,
        passed,
        total,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    #[test]
    fn validation_rejects_errors_but_not_warnings() {
        let mut model = parse_er("ENTITY A: X\nWEAK ENTITY B: Y\nREL R: A(1,1), B(0,n)").unwrap();
        assert!(validate_er(&model));
        let duplicate = model.entities[0].attrs[0].clone();
        model.entities[0].attrs.push(duplicate);
        assert!(!validate_er(&model));
        model.entities[0].attrs.pop();
        model.rels[0].ends[0].entity = "missing".into();
        assert!(!validate_er(&model));
    }

    use super::*;

    #[test]
    fn parser_handles_aliases_flags_comments_and_forward_references() {
        let m = parse_er(
            "REL R: A(1,*), B(0,N); /{Age}\nENTITY A|Alias: ID* # key\nWEAK ENTITY B: BID*\n",
        )
        .unwrap();
        assert_eq!(m.rels[0].ends[0].card.max, Max::Many('n'));
        assert!(m.entities[1].weak && m.rels[0].attrs[0].multi && m.rels[0].attrs[0].derived);
        assert_eq!(m.rels[0].ends[1].entity, "e2");
        assert_eq!(serde_json::to_value(&m).unwrap()["entities"][0]["id"], "e1");
    }

    #[test]
    fn parser_reports_line_for_invalid_ends_and_unknown_entities() {
        assert_eq!(
            parse_er("ENTITY A: ID*\nREL R: A(1,1), B(0,n)")
                .unwrap_err()
                .line,
            2
        );
        assert_eq!(
            parse_er("ENTITY A: ID*\nREL R: A(2,n), A(0,n)")
                .unwrap_err()
                .line,
            2
        );
        assert_eq!(parse_er("ENTITY A: ID*\nTABLE B").unwrap_err().line, 2);
    }

    #[test]
    fn grades_aliases_recursive_edges_and_missing_structure() {
        let key = parse_er("ENTITY Giáo viên|GV: MAGV*, {PHONE}\nWEAK ENTITY A: ID*\nIDENTIFYING REL R: GV(1,1), A(0,n)\nREL SELF: GV(0,n), GV(1,1)").unwrap();
        let mut student = parse_er("ENTITY giao vien: MAGV*, {PHONE}\nWEAK ENTITY A: ID*\nIDENTIFYING REL R: giao vien(1,1), A(0,n)\nREL OTHER: giao vien(1,1), giao vien(0,n)").unwrap();
        let full = grade_er(&student, &key);
        assert_eq!(full.passed, full.total);
        student.entities[1].weak = false;
        student.rels[0].identifying = false;
        assert_eq!(
            grade_er(&student, &key).total - grade_er(&student, &key).passed,
            2
        );
        student.entities.remove(1);
        assert!(grade_er(&student, &key)
            .checks
            .iter()
            .any(|c| c.message.contains("vì thiếu thực thể")));
    }

    #[test]
    fn grades_cards_attributes_and_extra_entities() {
        let key =
            parse_er("ENTITY A: ID*, {PHONE}\nENTITY B: ID*\nREL R: A(1,1), B(0,n); DATE").unwrap();
        let student = parse_er(
            "ENTITY A: ID*, PHONE\nENTITY B: ID*\nENTITY C: ID*\nREL R: A(0,1), B(0,n); DATE",
        )
        .unwrap();
        let grade = grade_er(&student, &key);
        assert!(grade
            .checks
            .iter()
            .any(|c| !c.ok && c.message.contains("đa trị")));
        assert!(grade
            .checks
            .iter()
            .any(|c| !c.ok && c.message.contains("A (0,1)")));
        assert!(grade.checks.iter().any(|c| c.message == "Thực thể thừa: C"));
    }

    #[test]
    fn grading_matches_renamed_relationships_by_cardinality() {
        let key = parse_er("ENTITY STUDENT: ID*\nENTITY CLASS: ID*\nREL MEMBER: STUDENT(1,1), CLASS(1,n)\nREL LEADER: CLASS(1,1), STUDENT(0,1)").unwrap();
        let student = parse_er("ENTITY STUDENT: ID*\nENTITY CLASS: ID*\nREL MANAGES: CLASS(1,1), STUDENT(0,1)\nREL ATTENDS: STUDENT(1,1), CLASS(1,n)").unwrap();
        let grade = grade_er(&student, &key);
        assert_eq!(grade.passed, grade.total, "{:?}", grade.checks);
        assert!(grade
            .checks
            .iter()
            .any(|c| c.message.contains("bạn đặt tên ATTENDS")));
    }

    #[test]
    fn grading_reports_both_swapped_cardinality_branches_in_one_check() {
        let key = parse_er(
            "ENTITY PROVINCE: ID*\nENTITY CITY: ID*\nREL CAPITAL: PROVINCE(1,1), CITY(0,1)",
        )
        .unwrap();
        let student = parse_er(
            "ENTITY PROVINCE: ID*\nENTITY CITY: ID*\nREL CAPITAL: PROVINCE(0,1), CITY(1,1)",
        )
        .unwrap();
        let grade = grade_er(&student, &key);
        let wrong: Vec<_> = grade.checks.iter().filter(|c| !c.ok).collect();
        assert_eq!(wrong.len(), 1);
        assert!(wrong[0].message.contains("PROVINCE (0,1)"));
        assert!(wrong[0].message.contains("CITY (1,1)"));
    }

    #[test]
    fn grading_rejects_a_relationship_replaced_by_an_entity() {
        let key = parse_er("ENTITY INVOICE: ID*\nENTITY PRODUCT: ID*\nREL DETAIL: INVOICE(1,n), PRODUCT(0,n); QUANTITY").unwrap();
        let student = parse_er("ENTITY INVOICE: ID*\nENTITY PRODUCT: ID*\nENTITY DETAIL: QUANTITY\nREL R1: INVOICE(1,n), DETAIL(1,1)\nREL R2: PRODUCT(0,n), DETAIL(1,1)").unwrap();
        let grade = grade_er(&student, &key);
        assert!(grade
            .checks
            .iter()
            .any(|c| !c.ok && c.message == "Thực thể thừa: DETAIL"));
        assert!(grade
            .checks
            .iter()
            .any(|c| !c.ok && c.message.starts_with("Thiếu mối kết hợp DETAIL")));
    }

    #[test]
    fn grading_rejects_an_entity_replaced_by_a_relationship() {
        let key = parse_er("ENTITY RESERVATION: ID*\nENTITY GUEST: ID*\nENTITY ROOM: ID*\nREL BOOKED: RESERVATION(1,1), GUEST(0,n)\nREL FOR: RESERVATION(1,1), ROOM(0,n)").unwrap();
        let student = parse_er(
            "ENTITY GUEST: ID*\nENTITY ROOM: ID*\nREL RESERVATION: GUEST(0,n), ROOM(0,n); ID",
        )
        .unwrap();
        let grade = grade_er(&student, &key);
        assert!(grade
            .checks
            .iter()
            .any(|c| !c.ok && c.message == "Thiếu thực thể RESERVATION"));
        assert_eq!(
            grade
                .checks
                .iter()
                .filter(|c| !c.ok && c.message.contains("vì thiếu thực thể"))
                .count(),
            2
        );
        assert!(grade
            .checks
            .iter()
            .any(|c| !c.ok && c.message.starts_with("Mối kết hợp thừa: RESERVATION")));
    }

    #[test]
    fn grading_rejects_ternary_relationship_split_into_binary_relationships() {
        let key = parse_er("ENTITY TEACHER: ID*\nENTITY COURSE: ID*\nENTITY CLASS: ID*\nREL TEACHES: TEACHER(0,n), COURSE(0,n), CLASS(1,n); TERM").unwrap();
        let student = parse_er("ENTITY TEACHER: ID*\nENTITY COURSE: ID*\nENTITY CLASS: ID*\nREL R1: TEACHER(0,n), COURSE(0,n)\nREL R2: COURSE(0,n), CLASS(1,n)\nREL R3: TEACHER(0,n), CLASS(1,n); TERM").unwrap();
        let grade = grade_er(&student, &key);
        assert!(grade
            .checks
            .iter()
            .any(|c| !c.ok && c.message.starts_with("Thiếu mối kết hợp TEACHES")));
        assert_eq!(
            grade
                .checks
                .iter()
                .filter(|c| !c.ok && c.message.starts_with("Mối kết hợp thừa:"))
                .count(),
            3
        );
    }

    #[test]
    fn grading_compares_normalized_names_but_not_abbreviations() {
        let key = parse_er("ENTITY Giáo viên|GV: MAGV*, NGSINH\nENTITY COURSE: ID*\nREL EXAM: GV(0,n), COURSE(0,n); NGTHI").unwrap();
        let student = parse_er("ENTITY giao vien: ma gv*, ngay sinh\nENTITY COURSE: ID*\nREL EXAM: giao vien(0,n), COURSE(0,n); ngay thi").unwrap();
        let grade = grade_er(&student, &key);
        let wrong: Vec<_> = grade.checks.iter().filter(|c| !c.ok).collect();
        assert_eq!(wrong.len(), 2, "{wrong:?}");
        assert!(wrong.iter().any(|c| c.message.contains("NGSINH")));
        assert!(wrong.iter().any(|c| c.message.contains("NGTHI")));
    }
}

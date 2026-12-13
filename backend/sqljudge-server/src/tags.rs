//! Danh mục chủ đề hiển thị cho sinh viên.
//!
//! Người soạn đề được ghi tag chi tiết trong `problem.toml` (`aggregate`, `having`, `not-exists`…).
//! Khi trả đề cho giao diện, các tag đó được gộp về một danh mục nhỏ, mỗi chủ đề một tên và một
//! màu cố định, để danh sách đề không có nhiều tag trùng ý ("GROUP BY" và "Aggregate Functions").
//! Tag không có trong danh mục được giữ nguyên.

use crate::models::TagDto;

struct Topic {
    slug: &'static str,
    name: &'static str,
    color_hex: &'static str,
    aliases: &'static [&'static str],
}

/// Thứ tự trong danh mục là thứ tự hiển thị (gần với thứ tự dạy trên lớp).
const TOPICS: &[Topic] = &[
    Topic {
        slug: "select",
        name: "SELECT & WHERE",
        color_hex: "#2563EB",
        aliases: &["select", "select-basics", "where", "distinct", "order-by"],
    },
    Topic {
        slug: "join",
        name: "JOIN",
        color_hex: "#7C3AED",
        aliases: &["join"],
    },
    Topic {
        slug: "group-by",
        name: "GROUP BY & HAVING",
        color_hex: "#0D9488",
        aliases: &["group-by", "having", "aggregate"],
    },
    Topic {
        slug: "subquery",
        name: "Subquery",
        color_hex: "#EA580C",
        aliases: &["subquery", "cte", "exists", "not-exists", "in"],
    },
    Topic {
        slug: "division",
        name: "Relational Division",
        color_hex: "#DB2777",
        aliases: &["division"],
    },
    Topic {
        slug: "null",
        name: "NULL",
        color_hex: "#64748B",
        aliases: &["null"],
    },
    Topic {
        slug: "date",
        name: "Date & Time",
        color_hex: "#CA8A04",
        aliases: &["date", "date-time"],
    },
    Topic {
        slug: "dml",
        name: "INSERT / UPDATE / DELETE",
        color_hex: "#DC2626",
        aliases: &["insert", "update", "delete", "dml"],
    },
    Topic {
        slug: "set-ops",
        name: "Set Operations",
        color_hex: "#059669",
        aliases: &["set-ops", "except", "intersect", "union"],
    },
    Topic {
        slug: "dai-so-quan-he",
        name: "Relational Algebra",
        color_hex: "#9333EA",
        aliases: &["dai-so-quan-he"],
    },
];

/// Gộp tag của một đề về danh mục chủ đề, bỏ trùng, xếp theo thứ tự danh mục.
pub fn canonical_tags(tags: &[TagDto]) -> Vec<TagDto> {
    let mut known: Vec<usize> = Vec::new();
    let mut unknown: Vec<TagDto> = Vec::new();
    for tag in tags {
        match TOPICS
            .iter()
            .position(|t| t.aliases.contains(&tag.slug.as_str()))
        {
            Some(i) if !known.contains(&i) => known.push(i),
            Some(_) => {}
            None if !unknown.iter().any(|u| u.slug == tag.slug) => unknown.push(tag.clone()),
            None => {}
        }
    }
    known.sort_unstable();
    known
        .into_iter()
        .map(|i| {
            let t = &TOPICS[i];
            TagDto {
                id: i32::try_from(i).unwrap_or(0) + 1,
                slug: t.slug.to_string(),
                name: t.name.to_string(),
                color_hex: t.color_hex.to_string(),
            }
        })
        .chain(unknown)
        .collect()
}

/// Vị trí của một chủ đề trong danh mục (theo slug đã gộp), `None` nếu không thuộc danh mục.
pub fn topic_position(slug: &str) -> Option<usize> {
    TOPICS.iter().position(|t| t.slug == slug)
}

/// Chuẩn hóa một tag thô về slug chủ đề hợp lệ trong danh mục; `None` nếu không thuộc danh mục.
pub fn canonical_slug(raw: &str) -> Option<&'static str> {
    let clean = raw.trim().to_ascii_lowercase();
    TOPICS
        .iter()
        .find(|t| t.slug == clean || t.aliases.contains(&clean.as_str()))
        .map(|t| t.slug)
}

/// Danh sách chủ đề chuẩn trả cho trang soạn đề.
pub fn catalog_topics() -> Vec<TagDto> {
    TOPICS
        .iter()
        .enumerate()
        .map(|(i, t)| TagDto {
            id: i32::try_from(i).unwrap_or(0) + 1,
            slug: t.slug.to_string(),
            name: t.name.to_string(),
            color_hex: t.color_hex.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(slug: &str) -> TagDto {
        TagDto {
            id: 99,
            slug: slug.to_string(),
            name: slug.to_string(),
            color_hex: "#3B82F6".to_string(),
        }
    }

    #[test]
    fn merges_detailed_tags_into_topics_in_catalog_order() {
        let out = canonical_tags(&[
            tag("subquery"),
            tag("aggregate"),
            tag("having"),
            tag("join"),
            tag("not-exists"),
        ]);
        let slugs: Vec<&str> = out.iter().map(|t| t.slug.as_str()).collect();
        assert_eq!(slugs, ["join", "group-by", "subquery"]);
        assert_eq!(out[1].name, "GROUP BY & HAVING");
    }

    #[test]
    fn sample_and_bank_spellings_end_up_identical() {
        let sample = canonical_tags(&[tag("select-basics")]);
        let bank = canonical_tags(&[tag("select"), tag("where"), tag("order-by")]);
        assert_eq!(sample.len(), 1);
        assert_eq!(bank.len(), 1);
        assert_eq!(sample[0].slug, bank[0].slug);
        assert_eq!(sample[0].color_hex, bank[0].color_hex);
    }

    #[test]
    fn unknown_tags_are_kept_once() {
        let out = canonical_tags(&[tag("window"), tag("window"), tag("update")]);
        let slugs: Vec<&str> = out.iter().map(|t| t.slug.as_str()).collect();
        assert_eq!(slugs, ["dml", "window"]);
    }

    #[test]
    fn set_operations_and_relational_algebra_count_as_topics() {
        let out = canonical_tags(&[
            tag("dai-so-quan-he"),
            tag("except"),
            tag("intersect"),
            tag("union"),
        ]);
        let slugs: Vec<&str> = out.iter().map(|t| t.slug.as_str()).collect();
        assert_eq!(slugs, ["set-ops", "dai-so-quan-he"]);
        assert!(slugs.iter().all(|slug| topic_position(slug).is_some()));
    }

    #[test]
    fn canonical_slug_validates_aliases_and_rejects_freeform() {
        assert_eq!(canonical_slug("date-time"), Some("date"));
        assert_eq!(canonical_slug("division"), Some("division"));
        assert_eq!(canonical_slug("SELECT"), Some("select"));
        assert_eq!(canonical_slug("except"), Some("set-ops"));
        assert_eq!(canonical_slug("intersect"), Some("set-ops"));
        assert_eq!(canonical_slug("union"), Some("set-ops"));
        assert_eq!(canonical_slug("dai-so-quan-he"), Some("dai-so-quan-he"));
        assert_eq!(canonical_slug("Tag Tu Do!!"), None);
    }
}

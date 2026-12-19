#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Bộ chấm phụ thuộc hàm ở server phải cho cùng đề và cùng kết quả với `frontend/src/lib/fd.ts`.

use sqljudge_server::fd::{check, generate, FdKind};

fn letters(mask: u32) -> String {
    (0..10u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| char::from(b'A' + i))
        .collect()
}

#[test]
fn matches_typescript_generator_and_grader() {
    let cases: serde_json::Value = serde_json::from_str(include_str!("fixtures/fd.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let kind = FdKind::parse(case["kind"].as_str().unwrap()).unwrap();
        let seed = u32::try_from(case["seed"].as_u64().unwrap()).unwrap();
        let tag = format!("{kind:?} #{seed}");
        let ex = generate(seed, kind).unwrap();
        assert_eq!(ex.attrs as u64, case["attrs"].as_u64().unwrap(), "{tag}");
        let fds: Vec<String> = ex
            .fds
            .iter()
            .map(|f| format!("{}>{}", letters(f.lhs), letters(f.rhs)))
            .collect();
        assert_eq!(serde_json::json!(fds), case["fds"], "{tag}");
        assert_eq!(
            letters(ex.target),
            case["target"].as_str().unwrap(),
            "{tag}"
        );
        for pair in case["answers"].as_array().unwrap() {
            let answer = pair[0].as_str().unwrap();
            assert_eq!(
                check(&ex, kind, answer),
                pair[1].as_bool().unwrap(),
                "{tag}: {answer}"
            );
        }
    }
}

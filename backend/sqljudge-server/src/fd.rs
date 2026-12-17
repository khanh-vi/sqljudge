//! Phụ thuộc hàm: sinh đề theo hạt giống và chấm đáp án ở server.
//!
//! Bản Rust của `frontend/src/lib/fd.ts`: cùng (dạng, số đề) phải ra đúng đề mà trình duyệt hiện.
//! `tests/fd_fixtures.rs` so với dữ liệu sinh từ bản TypeScript.

const LETTERS: &[u8] = b"ABCDEFGHIJ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FdKind {
    Closure,
    Keys,
    NormalForm,
    MinimalCover,
}

impl FdKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "closure" => Some(Self::Closure),
            "keys" => Some(Self::Keys),
            "normal-form" => Some(Self::NormalForm),
            "minimal-cover" => Some(Self::MinimalCover),
            _ => None,
        }
    }
}

/// Phụ thuộc hàm dưới dạng mặt nạ bit (bit i = thuộc tính thứ i).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fd {
    pub lhs: u32,
    pub rhs: u32,
}

#[derive(Debug, Clone)]
pub struct Exercise {
    pub attrs: usize,
    pub fds: Vec<Fd>,
    /// Tập cần tìm bao đóng (0 với các dạng khác).
    pub target: u32,
}

/// mulberry32, khớp `rng` của fd.ts.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() * n as f64) as usize
    }
}

fn closure(x: u32, fds: &[Fd]) -> u32 {
    let mut c = x;
    loop {
        let before = c;
        for f in fds {
            if f.lhs & c == f.lhs {
                c |= f.rhs;
            }
        }
        if c == before {
            return c;
        }
    }
}

/// Số phụ thuộc trong F làm bao đóng lớn thêm (số bước giải).
fn closure_steps(x: u32, fds: &[Fd]) -> usize {
    let (mut c, mut steps) = (x, 0);
    loop {
        let before = c;
        for f in fds {
            if f.lhs & c == f.lhs && f.rhs & !c != 0 {
                c |= f.rhs;
                steps += 1;
            }
        }
        if c == before {
            return steps;
        }
    }
}

fn bits(mask: u32) -> impl Iterator<Item = u32> {
    (0..32).map(|i| 1 << i).filter(move |b| mask & b != 0)
}

fn all_mask(n: usize) -> u32 {
    (1 << n) - 1
}

/// Tất cả khóa và tập trung gian.
fn keys(n: usize, fds: &[Fd]) -> (Vec<u32>, u32) {
    let all = all_mask(n);
    let (mut lhs, mut rhs) = (0, 0);
    for f in fds {
        lhs |= f.lhs;
        rhs |= f.rhs & !f.lhs;
    }
    let source = all & !rhs;
    let middle = lhs & rhs;
    let mid: Vec<u32> = bits(middle).collect();
    let mut subsets: Vec<u32> = (0..1u32 << mid.len())
        .map(|s| {
            mid.iter()
                .enumerate()
                .filter(|(j, _)| s & (1 << j) != 0)
                .fold(0, |m, (_, b)| m | b)
        })
        .collect();
    subsets.sort_by_key(|m| (m.count_ones(), *m));
    let mut found: Vec<u32> = Vec::new();
    for s in subsets {
        let m = source | s;
        if !found.iter().any(|k| k & m == *k) && closure(m, fds) == all {
            found.push(m);
        }
    }
    (found, middle)
}

/// 1, 2, 3 = 1NF, 2NF, 3NF; 4 = BCNF.
pub fn normal_form(n: usize, fds: &[Fd]) -> u8 {
    let all = all_mask(n);
    let (ks, _) = keys(n, fds);
    let prime = ks.iter().fold(0, |a, k| a | k);
    let nonprime = all & !prime;
    for k in &ks {
        let mut part = (k.wrapping_sub(1)) & k;
        while part != 0 {
            if closure(part, fds) & nonprime & !part != 0 {
                return 1;
            }
            part = (part - 1) & k;
        }
    }
    let mut bcnf = true;
    for f in fds {
        for a in bits(f.rhs & !f.lhs) {
            if closure(f.lhs, fds) == all {
                continue;
            }
            if prime & a == 0 {
                return 2;
            }
            bcnf = false;
        }
    }
    if bcnf {
        4
    } else {
        3
    }
}

fn dedupe(g: &mut Vec<Fd>) {
    let mut seen = Vec::new();
    g.retain(|f| {
        let new = !seen.contains(f);
        seen.push(*f);
        new
    });
}

/// Số bước của lời giải phủ tối thiểu (dùng để chọn đề giống fd.ts).
fn minimal_cover_steps(fds: &[Fd]) -> usize {
    let mut g: Vec<Fd> = fds
        .iter()
        .flat_map(|f| bits(f.rhs & !f.lhs).map(|a| Fd { lhs: f.lhs, rhs: a }))
        .collect();
    dedupe(&mut g);
    let mut steps = 1;
    for i in 0..g.len() {
        for b in bits(g[i].lhs) {
            let f = g[i];
            if f.lhs & b == 0 || f.lhs.count_ones() == 1 {
                continue;
            }
            if closure(f.lhs & !b, &g) & f.rhs == f.rhs {
                steps += 1;
                g[i].lhs = f.lhs & !b;
            }
        }
    }
    dedupe(&mut g);
    let mut i = 0;
    while i < g.len() {
        let mut rest = g.clone();
        let f = rest.remove(i);
        if closure(f.lhs, &rest) & f.rhs == f.rhs {
            steps += 1;
            g = rest;
        } else {
            i += 1;
        }
    }
    steps
}

/// Rút `count` thuộc tính không lặp, trả mặt nạ.
fn pick(rand: &mut Rng, count: usize, from: u32) -> u32 {
    let mut pool: Vec<u32> = bits(from).collect();
    let mut out: u32 = 0;
    while out.count_ones() < count as u32 && !pool.is_empty() {
        let i = rand.below(pool.len());
        out |= pool.remove(i);
    }
    out
}

fn random_fds(rand: &mut Rng, n: usize, count: usize) -> Vec<Fd> {
    let mut fds: Vec<Fd> = Vec::new();
    for _ in 0..200 {
        if fds.len() >= count {
            break;
        }
        let size = if rand.next() < 0.55 {
            1
        } else if rand.next() < 0.85 {
            2
        } else {
            3
        };
        let lhs = pick(rand, size, all_mask(n));
        let size = if rand.next() < 0.7 { 1 } else { 2 };
        let rhs = pick(rand, size, all_mask(n) & !lhs);
        let fd = Fd { lhs, rhs };
        if rhs != 0 && !fds.contains(&fd) {
            fds.push(fd);
        }
    }
    fds
}

/// Sinh đề; `None` khi số đề đó không sinh được (giống lỗi của bản TypeScript).
pub fn generate(seed: u32, kind: FdKind) -> Option<Exercise> {
    let mut rand = Rng(seed);
    let want_form = rand.below(4) as u8 + 1;
    for _ in 0..500 {
        let n = 5 + rand.below(3);
        let count = 3 + rand.below(3);
        let fds = random_fds(&mut rand, n, count);
        let (ks, middle) = keys(n, &fds);
        if ks.len() > 3 {
            continue;
        }
        let mut target = 0;
        let ok = match kind {
            FdKind::Closure => {
                let mut chosen = 0;
                for i in 0..n {
                    if rand.next() < 0.3 && chosen < 2 {
                        target |= 1 << i;
                        chosen += 1;
                    }
                }
                target != 0
                    && closure_steps(target, &fds) >= 2
                    && closure(target, &fds) != all_mask(n)
            }
            FdKind::Keys => middle.count_ones() >= 2,
            FdKind::NormalForm => normal_form(n, &fds) == want_form,
            FdKind::MinimalCover => minimal_cover_steps(&fds) >= 3,
        };
        if ok {
            return Some(Exercise {
                attrs: n,
                fds,
                target,
            });
        }
    }
    None
}

/// Đọc "AB", "{A, B}" thành mặt nạ; `None` nếu có ký tự ngoài lược đồ.
fn attr_set(text: &str, n: usize) -> Option<u32> {
    let mut mask = 0;
    for c in text.chars() {
        if c.is_whitespace() || "{}()+⁺,∅".contains(c) {
            continue;
        }
        let i = LETTERS[..n]
            .iter()
            .position(|l| char::from(*l) == c.to_ascii_uppercase())?;
        mask |= 1 << i;
    }
    Some(mask)
}

fn key_list(text: &str, n: usize) -> Option<Vec<u32>> {
    let groups: Vec<&str> = if text.contains('{') {
        text.split('{')
            .skip(1)
            .filter_map(|p| p.split_once('}').map(|(g, _)| g))
            .collect()
    } else {
        text.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
            .collect()
    };
    let mut out = Vec::new();
    for g in groups {
        let m = attr_set(g, n)?;
        if m != 0 {
            out.push(m);
        }
    }
    Some(out)
}

/// Bỏ nhãn kiểu "f1:" ở đầu vế trái.
fn strip_label(s: &str) -> &str {
    match s.split_once(':') {
        Some((label, rest))
            if label.trim().starts_with(|c: char| c.is_ascii_alphabetic())
                && label
                    .trim()
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_') =>
        {
            rest
        }
        _ => s,
    }
}

fn parse_fds(text: &str, n: usize) -> Option<Vec<Fd>> {
    let mut src = text.trim_start();
    if let Some(rest) = src.strip_prefix(['F', 'f']) {
        if let Some(rest) = rest.trim_start().strip_prefix('=') {
            src = rest;
        }
    }
    let mut src = src.replace(['{', '}'], "\n").replace("=>", "→");
    src = src.replace(['⟶', '⇒'], "→");
    while src.contains("--") {
        src = src.replace("--", "-");
    }
    let src = src.replace("->", "→");

    let mut out = Vec::new();
    for chunk in src.split([';', '\n']) {
        let chunk = chunk.trim();
        if chunk.is_empty() {
            continue;
        }
        let parts: Vec<&str> = chunk.split('→').collect();
        if parts.len() < 2 {
            return None;
        }
        let mut lhs = vec![parts[0]];
        let mut rhs = Vec::new();
        for p in &parts[1..parts.len() - 1] {
            let (r, l) = p.rsplit_once(',')?;
            rhs.push(r);
            lhs.push(l);
        }
        rhs.push(parts[parts.len() - 1]);
        for (l, r) in lhs.into_iter().zip(rhs) {
            let fd = Fd {
                lhs: attr_set(strip_label(l), n)?,
                rhs: attr_set(r, n)?,
            };
            if fd.lhs == 0 || fd.rhs == 0 {
                return None;
            }
            out.push(fd);
        }
    }
    Some(out)
}

fn is_minimal_cover(f: &[Fd], g: &[Fd]) -> bool {
    let covers = |a: &[Fd], b: &[Fd]| b.iter().all(|x| closure(x.lhs, a) & x.rhs == x.rhs);
    if !covers(f, g) || !covers(g, f) {
        return false;
    }
    g.iter().enumerate().all(|(i, x)| {
        let mut rest = g.to_vec();
        rest.remove(i);
        x.rhs.count_ones() == 1
            && x.lhs & x.rhs == 0
            && !(x.lhs.count_ones() > 1
                && bits(x.lhs).any(|b| closure(x.lhs & !b, g) & x.rhs == x.rhs))
            && closure(x.lhs, &rest) & x.rhs != x.rhs
    })
}

/// Chấm đáp án, cùng quy tắc với `checkAnswer` của fd.ts.
pub fn check(ex: &Exercise, kind: FdKind, answer: &str) -> bool {
    let n = ex.attrs;
    match kind {
        FdKind::Closure => attr_set(answer, n) == Some(closure(ex.target, &ex.fds)),
        FdKind::Keys => {
            let (want, _) = keys(n, &ex.fds);
            key_list(answer, n).is_some_and(|got| {
                got.iter().all(|k| want.contains(k)) && want.iter().all(|k| got.contains(k))
            })
        }
        FdKind::NormalForm => {
            let text: String = answer
                .to_uppercase()
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            let text = text.strip_prefix("DẠNGCHUẨN").unwrap_or(&text);
            let got = match text.chars().next() {
                _ if text == "BC" || text == "BCNF" => 4,
                Some('1') => 1,
                Some('2') => 2,
                Some('3') => 3,
                _ => 0,
            };
            got == normal_form(n, &ex.fds)
        }
        FdKind::MinimalCover => parse_fds(answer, n).is_some_and(|g| is_minimal_cover(&ex.fds, &g)),
    }
}

//! 실험에 쓰인 줄 필터와 겹침 처리. 입력 지문 저장은 생략한다.
use crate::Piece;
pub fn split(id: usize, text: &str, limit: usize, overlap: usize) -> Vec<Piece> {
    assert!(limit > 0 && overlap < limit);
    let mut pieces = Vec::new();
    append_body(&mut pieces, id, text, limit, overlap, &mut Stats::default());
    pieces
}
fn clean(s: &str) -> String {
    let filtered: String = s
        .chars()
        .filter(|&c| {
            c.is_whitespace() || (!c.is_control() && !matches!(c, '\u{feff}' | '\u{200b}'))
        })
        .collect();
    let text = filtered.split_whitespace().collect::<Vec<_>>().join(" ");
    if matches!(
        text.to_ascii_lowercase().as_str(),
        "-" | "nan" | "null" | "n/a"
    ) {
        String::new()
    } else {
        text
    }
}
fn sensitive(line: &str) -> bool {
    if line.contains(['@', '＠', '﹫', '☎', '☏', '📞', '📱', '📠']) {
        return true;
    }
    let mut digits = 0;
    let mut key = String::new();
    for c in line.chars() {
        let c = match c {
            'Ａ'..='Ｚ' | 'ａ'..='ｚ' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
            _ => c,
        };
        if c.is_numeric() {
            digits += 1;
            if digits >= 7 {
                return true;
            }
        } else if c.is_alphabetic() && !matches!(c, 'x' | 'X' | 'o' | 'O') {
            digits = 0;
        }
        if c.is_alphanumeric() {
            key.push(c.to_ascii_lowercase());
        }
    }
    if key.is_empty() || key.chars().all(char::is_numeric) {
        return true;
    }
    if line.contains(['*', '＊', '●', '○', '×'])
        && key.chars().filter(|c| c.is_numeric()).count() >= 3
    {
        return true;
    }
    // 표에서 이름만 독립된 셀로 추출되는 경우를 포함한다.
    if (2..=4).contains(&key.chars().count()) && key.chars().all(|c| matches!(c, '가'..='힣')) {
        return true;
    }
    const LABELS: &[&str] = &[
        "연락",
        "전화",
        "휴대",
        "핸드폰",
        "내선",
        "통화",
        "카카오톡",
        "카톡",
        "팩스",
        "문의",
        "담당",
        "메일",
        "전자우편",
        "개인정보",
        "고유식별",
        "신분증",
        "인적사항",
        "성별",
        "성명",
        "이름",
        "서명",
        "날인",
        "생년",
        "주민",
        "여권",
        "외국인등록",
        "면허번호",
        "사업자등록",
        "계좌",
        "예금주",
        "주소",
        "거주지",
        "소재지",
        "대표자",
        "대표이사",
        "책임자",
        "직위",
        "직급",
        "직책",
        "주무관",
        "사무관",
        "과장",
        "팀장",
        "대리",
        "차장",
        "부장",
        "실장",
        "연구원",
        "교수",
        "위원장",
        "작성자",
        "신청인",
        "수신인",
        "수령인",
        "위임인",
        "수임인",
        "tel",
        "phone",
        "mobile",
        "fax",
        "mail",
        "contact",
        "address",
        "birth",
        "name",
    ];
    if LABELS.iter().any(|label| key.contains(*label)) {
        return true;
    }
    let compact: String = line
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    ["(at)", "[at]", "{at}", "[dot]", "(dot)", "h.p.", "hp:"]
        .iter()
        .any(|tag| compact.contains(*tag))
}
#[derive(Default)]
struct Stats {
    shared: usize,
    repeats: usize,
    edges: usize,
}
fn append_body(
    out: &mut Vec<Piece>,
    id: usize,
    body: &str,
    limit: usize,
    overlap: usize,
    stats: &mut Stats,
) {
    let start = out.len();
    let mut group = Vec::new();
    let mut flush = |group: &mut Vec<String>| {
        if group.is_empty() {
            return;
        }
        let mut buf = String::new();
        let mut prev = String::new();
        let mut copied = 0;
        let mut recovered = String::new();
        let mut push = |s: String, shared: usize| {
            if s.is_empty() {
                return;
            }
            if !prev.is_empty() {
                stats.edges += 1
            }
            if shared > 0 {
                assert!(prev.ends_with(&s.chars().take(shared).collect::<String>()));
                stats.repeats += 1;
                stats.shared += shared;
            }
            assert!(s.chars().count() > shared && s.chars().count() <= limit);
            recovered.extend(s.chars().skip(shared).filter(|c| !c.is_whitespace()));
            prev = s.clone();
            out.push(Piece {
                doc_id: id,
                part: out.len() - start + 1,
                text: s,
            });
        };
        for line in group.iter() {
            let mut rest = line.as_str();
            if !buf.is_empty() {
                if buf.chars().count() + 1 + rest.chars().take(limit).count() > limit {
                    let room = limit.saturating_sub(1 + rest.chars().count());
                    let tail = tail(&buf, overlap.min(room));
                    push(std::mem::take(&mut buf), copied);
                    copied = tail.chars().count();
                    buf = tail;
                    if copied > 0 {
                        buf.push('\n');
                    }
                } else {
                    buf.push('\n');
                }
            }
            while let Some((end, _)) = rest.char_indices().nth(limit - buf.chars().count()) {
                buf.push_str(rest[..end].trim_end());
                let suffix = tail(&buf, overlap);
                push(std::mem::take(&mut buf), copied);
                copied = suffix.chars().count();
                buf = suffix;
                rest = rest[end..].trim_start();
            }
            buf.push_str(rest);
        }
        push(buf, copied);
        let expected: String = group
            .iter()
            .flat_map(|s| s.chars())
            .filter(|c| !c.is_whitespace())
            .collect();
        assert!(recovered == expected);
        group.clear()
    };
    for raw in body.split(['\n', '\r', '\u{000c}', '\u{0085}', '\u{2028}', '\u{2029}']) {
        let line = clean(raw);
        if line.is_empty() {
            continue;
        }
        if sensitive(&line) {
            flush(&mut group)
        } else {
            group.push(line)
        }
    }
    flush(&mut group);
}
fn tail(s: &str, k: usize) -> String {
    s.chars()
        .skip(s.chars().count().saturating_sub(k))
        .collect::<String>()
        .trim_start()
        .to_string()
}

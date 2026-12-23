//! 실험의 BM25 계산과 두 순위 결합. 모델 로딩은 이 예제의 범위에서 제외했다.
use crate::Piece;
use std::collections::{BTreeMap, HashMap, HashSet};
#[derive(Debug, Clone)]
pub struct Hit {
    pub doc_id: usize,
    pub score: f32,
    pub part: usize,
}
pub fn rank(pieces: &[Piece], q: &str) -> Vec<Hit> {
    let q = q.trim();
    if q.is_empty() {
        return vec![];
    }
    let postings = lexical_index(pieces);
    let mut best: HashMap<usize, (&Piece, f32)> = HashMap::new();
    let mut consider = |i: usize, score: f32| {
        let p = &pieces[i];
        let entry = best.entry(p.doc_id).or_insert((p, score));
        if score > entry.1 || (score == entry.1 && p.part < entry.0.part) {
            *entry = (p, score);
        }
    };
    let mut scores = HashMap::new();
    // 질의어는 고정 순서로 한 번씩만 더해 반복어와 반올림 순서의 영향을 줄인다.
    for term in terms(q, true).keys() {
        if let Some(rows) = postings.get(term) {
            for &(i, weight) in rows {
                *scores.entry(i).or_insert(0.0) += weight;
            }
        }
    }
    for (i, score) in scores {
        consider(i, score);
    }
    let mut ranked: Vec<_> = best.into_values().collect();
    ranked.sort_unstable_by(|(a, x), (b, y)| {
        if x == y {
            a.doc_id.cmp(&b.doc_id)
        } else {
            y.total_cmp(x)
        }
    });
    ranked
        .into_iter()
        .take(3)
        .map(|(p, score)| Hit {
            doc_id: p.doc_id,
            part: p.part,
            score,
        })
        .collect()
}
#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Term {
    Word(String),
    Pair(char, char),
    Syllable(char),
}

// 한 글자 질의도 '숲'과 '숲길'처럼 매칭하되 긴 질의를 낱글자 일치로 과대평가하지 않는다.
fn terms(text: &str, query: bool) -> BTreeMap<Term, usize> {
    let is_hangul = |c: char| ('가'..='힣').contains(&c);
    let mut counts = BTreeMap::new();
    let mut add = |term| *counts.entry(term).or_insert(0) += 1;
    for word in text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        let length = word.chars().count();
        let mut prev = None;
        for c in word.chars() {
            if is_hangul(c) {
                if !query || length == 1 {
                    add(Term::Syllable(c));
                }
                if let Some(left) = prev {
                    add(Term::Pair(left, c));
                }
                prev = Some(c);
            } else {
                prev = None;
            }
        }
        // 한두 글자 한글 어절은 이미 음절 또는 쌍으로 세었다.
        if length > 2 && word.chars().all(is_hangul) {
            add(Term::Word(word.to_owned()));
        }
        // ‘AI기반’, ‘2026년’처럼 한글과 붙여 쓴 약어와 숫자도 찾는다.
        for token in word.split(is_hangul).filter(|s| !s.is_empty()) {
            add(Term::Word(token.to_owned()));
        }
    }
    counts
}

type Postings = HashMap<Term, Vec<(usize, f32)>>;

fn lexical_index(pieces: &[Piece]) -> Postings {
    let mut postings = Postings::new();
    if pieces.is_empty() {
        return postings;
    }
    let docs = pieces
        .iter()
        .map(|p| p.doc_id)
        .collect::<HashSet<_>>()
        .len() as f32;
    let lengths: Vec<_> = pieces
        .iter()
        .map(|p| p.text.chars().filter(|c| c.is_alphanumeric()).count() as f32)
        .collect();
    let avg_len = (lengths.iter().sum::<f32>() / pieces.len() as f32).max(1.0);
    for (i, p) in pieces.iter().enumerate() {
        for (term, tf) in terms(&p.text, false) {
            postings.entry(term).or_default().push((i, tf as f32));
        }
    }
    // BM25의 빈도와 길이 보정은 조각별로, 희소성은 같은 제목이 반복되는 공고 단위로 계산한다.
    const K1: f32 = 1.2;
    const B: f32 = 0.75;
    for rows in postings.values_mut() {
        let df = rows
            .iter()
            .map(|&(i, _)| pieces[i].doc_id)
            .collect::<HashSet<_>>()
            .len() as f32;
        let idf = ((docs - df + 0.5) / (df + 0.5)).ln_1p();
        for (i, weight) in rows {
            let tf = *weight;
            let norm = K1 * (1.0 - B + B * lengths[*i] / avg_len);
            *weight = idf * tf * (K1 + 1.0) / (tf + norm);
        }
    }
    postings
}
/// 각 검색 방법에서 상위 세 후보의 역순위를 합한다. 동점일 때 의미 순위를 우선한다.
pub fn fuse(lex: &[Hit], dense: &[Hit]) -> Vec<Hit> {
    // 0부터 시작하는 위치 0, 1, 2는 각각 1~3위다. 3은 해당 목록에 없음을 뜻한다.
    const MISSING: usize = 3;
    const WEIGHTS: [f32; 4] = [1.0, 0.5, 1.0 / 3.0, 0.0];
    let mut positions = HashMap::new();
    for (side, hits) in [lex, dense].into_iter().enumerate() {
        for (i, hit) in hits.iter().take(3).enumerate() {
            let pair = positions.entry(hit.doc_id).or_insert([MISSING; 2]);
            pair[side] = pair[side].min(i);
        }
    }

    let mut ranked: Vec<_> = positions
        .into_values()
        .map(|[b, d]| {
            let source = if d <= b { &dense[d] } else { &lex[b] };
            (WEIGHTS[b] + WEIGHTS[d], d, source)
        })
        .collect();
    ranked.sort_unstable_by(|(x, dx, a), (y, dy, b)| {
        y.total_cmp(x)
            .then(dx.cmp(dy))
            .then(a.doc_id.cmp(&b.doc_id))
    });
    ranked
        .into_iter()
        .take(3)
        .map(|(score, _, source)| Hit {
            score,
            ..source.clone()
        })
        .collect()
}

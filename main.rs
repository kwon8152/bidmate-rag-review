//! 두 가지 실습을 분리한다. 첫째는 가상 문서 검색, 둘째는 실제 순위 기록의 재채점이다.
mod chunk;
mod search;
use search::Hit;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Debug)]
pub struct Piece {
    doc_id: usize,
    part: usize,
    text: String,
}

fn demo(q: &str) {
    let docs = [
        "별빛마을 작은도서관에서 어린이 독서 프로그램을 운영합니다.\n방학 독서 교실을 준비합니다.",
        "달빛마을 작은도서관의 도서 대출 시스템을 구축합니다.\n무인 반납기를 연결합니다.",
        "은하마을 체육관에 출입 확인 시스템을 설치합니다.",
    ];
    // 짧은 가상 자료에서도 조각 경계가 보이도록 예제만 최대 32자를 사용한다.
    let pieces: Vec<_> = docs
        .iter()
        .enumerate()
        .flat_map(|(i, t)| chunk::split(i + 1, t, 32, 0))
        .collect();
    println!("가상 공고 검색 · {q}");
    let hits = search::rank(&pieces, q);
    if hits.is_empty() {
        println!("일치하는 검색어가 없습니다.");
    }
    for h in hits {
        println!(
            "공고 {} · 조각 {} · {:.3}점   {}",
            h.doc_id,
            h.part,
            h.score,
            pieces
                .iter()
                .find(|p| p.doc_id == h.doc_id && p.part == h.part)
                .unwrap()
                .text
        );
    }
}

fn parse(s: &str) -> Vec<Hit> {
    let list: Vec<_> = s
        .split(',')
        .map(|v| Hit {
            doc_id: v.parse().expect("숫자 태그"),
            score: 0.0,
            part: 0,
        })
        .collect();
    assert_eq!(list.len(), 3);
    assert_eq!(
        list.iter().map(|h| h.doc_id).collect::<BTreeSet<_>>().len(),
        3
    );
    list
}

#[derive(Default)]
struct Score {
    first: usize,
    found: usize,
    rr: f64,
}
impl Score {
    fn add(&mut self, rank: usize) {
        assert!(rank <= 3);
        self.first += usize::from(rank == 1);
        if rank > 0 {
            self.found += 1;
            self.rr += 1.0 / rank as f64;
        }
    }
    fn report(&self) -> String {
        format!("{} / {} / {:.3}", self.first, self.found, self.rr / 10.0)
    }
}

fn replay(data: &str) {
    let mut seen = BTreeSet::new();
    let mut whole = BTreeMap::new();
    let mut scores: BTreeMap<(usize, usize), [Score; 3]> = BTreeMap::new();
    for row in data.lines().skip(1) {
        let cols: Vec<_> = row.split('\t').collect();
        assert_eq!(cols.len(), 7);
        let num = |i: usize| cols[i].parse::<usize>().expect("숫자 열");
        let setting = (num(0), num(1));
        assert!([(200, 0), (300, 0), (500, 0), (300, 30), (300, 60)].contains(&setting));
        let q = num(2);
        assert!((1..=10).contains(&q) && seen.insert((setting, q)));
        let baseline = num(3);
        if let Some(prev) = whole.insert(q, baseline) {
            assert_eq!(baseline, prev);
        }
        let k = parse(cols[4]);
        let d = parse(cols[5]);
        let f = search::fuse(&k, &d);
        assert!(
            f.iter()
                .map(|h| h.doc_id)
                .eq(parse(cols[6]).iter().map(|h| h.doc_id)),
            "결합 순위 불일치 {setting:?} 문항 {q}"
        );
        let entry = scores.entry(setting).or_default();
        for (s, hits) in entry.iter_mut().zip([k, d, f]) {
            // 각 행에서 정답 후보의 태그는 0이다. 순위는 1부터 시작하며 0위는 미포함을 뜻한다.
            s.add(hits.iter().position(|h| h.doc_id == 0).map_or(0, |i| i + 1));
        }
    }
    assert_eq!(seen.len(), 50);
    let mut b = Score::default();
    for n in whole.values() {
        b.add(*n);
    }
    println!("\n기존 10문항 재채점 · 1위 적중 수 / 상위 3개 적중 수 / MRR@3");
    println!("전체 글 BM25   {}", b.report());
    println!("길이+겹침     BM25             E5               결합");
    for ((n, o), [k, d, f]) in scores {
        println!(
            "{n}+{o:<6}    {:<17}{:<17}{}",
            k.report(),
            d.report(),
            f.report()
        );
    }
}

fn main() {
    demo(
        &std::env::args()
            .nth(1)
            .unwrap_or_else(|| "도서 대출 시스템".to_string()),
    );
    replay(include_str!("ranks.tsv"));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlap() {
        let v = chunk::split(1, "가나다라마바사아자차카타", 6, 2);
        assert_eq!(
            v.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(),
            ["가나다라마바", "마바사아자차", "자차카타"]
        );
    }
    #[test]
    fn skip_sensitive() {
        let v = chunk::split(1, "도서 대출 관리\n담당 정보\n독서 행사 기획", 500, 30);
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].text, "독서 행사 기획");
    }
    #[test]
    fn top_piece_and_empty() {
        let mut v = chunk::split(1, "도서 대출 관리\n독서 토론 도서", 8, 0);
        v.extend(chunk::split(2, "달빛 소풍 안내", 8, 0));
        assert_eq!(search::rank(&v, "도서").len(), 1);
        assert!(search::rank(&v, "비행기").is_empty());
    }
    #[test]
    fn tie() {
        assert_eq!(search::fuse(&parse("1,2,3"), &parse("2,1,4"))[0].doc_id, 2);
    }
    #[test]
    fn recompute() {
        replay(include_str!("ranks.tsv"));
    }
    #[test]
    fn metric() {
        let mut s = Score::default();
        for n in [0, 1, 2, 3] {
            s.add(n);
        }
        assert_eq!((s.first, s.found), (1, 3));
        assert!((s.rr - 11.0 / 6.0).abs() < 1e-8);
    }
}

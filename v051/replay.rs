//! 10건을 대상으로 한 V0.5.1 순위 재채점. 원문이나 API 연결이 필요하지 않다.
use std::collections::BTreeSet;
fn main() {
    let input = include_str!("ranks.tsv");
    for (group, size) in [("N", 10), ("O", 10), ("X", 5)] {
        let mut seen = BTreeSet::new();
        let mut hits = [[0usize; 4]; 2];
        let mut returned = [0usize; 2];
        for row in input.lines().skip(1).filter(|row| row.starts_with(group)) {
            let f: Vec<_> = row.split('\t').collect();
            assert_eq!(f.len(), 5);
            let q = f[0][1..].parse::<usize>().unwrap();
            assert!((1..=size).contains(&q) && seen.insert(q));
            for i in 0..2 {
                let n = f[i + 3].parse::<usize>().unwrap();
                assert!(n <= 3);
                returned[i] += usize::from(n > 0);
                if group == "X" {
                    assert_eq!(f[i + 1], "-");
                    continue;
                }
                let r = f[i + 1].parse::<usize>().unwrap();
                assert!(r <= n);
                hits[i][r] += 1; // 0이면 상위 세 후보 안에 정답이 없다.
            }
        }
        assert_eq!(seen.len(), size);
        for (i, label) in ["본문", "본문+요약"].iter().enumerate() {
            if group == "X" {
                println!("{group} {label} 후보 반환 {}/{size}", returned[i]);
            } else {
                let [_, one, two, three] = hits[i];
                let mrr = (one * 6 + two * 3 + three * 2) as f64 / (6 * size) as f64;
                println!(
                    "{group} {label} 1위 {one}/{size} · 상위 3개 {}/{size} · MRR@3 {mrr:.3}",
                    one + two + three
                );
            }
        }
    }
}

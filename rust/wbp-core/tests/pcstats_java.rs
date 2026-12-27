//! The dungeon completions read from characters' statistics strings match the Java's `RealmCharacterStats`: six from
//! the recorded session, and made-up ones (16 and 32 flag bytes, stats the pup doesn't know at the end, cut short,
//! junk after). `pcstats-java.txt` is what the Java decoder said for each (first line: its dungeon names).

#[test]
fn completions_match_the_java() {
    let input = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/pcstats.txt"
    ))
    .unwrap();
    let java = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/pcstats-java.txt"
    ))
    .unwrap();
    let mut j = java.lines();
    let names: Vec<&str> = j.next().unwrap().split('|').collect();
    let ours: Vec<&str> = wbp_core::pcstats::DUNGEONS.iter().map(|d| d.0).collect();
    assert_eq!(ours, names);
    let mut n = 0;
    for (l, want) in input.lines().filter(|l| !l.is_empty()).zip(j) {
        let got = match wbp_core::pcstats::completion_counts(l) {
            Some(c) => c
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(","),
            None => "null".into(),
        };
        assert_eq!(got, want, "line {}: {l}", n + 1);
        n += 1;
    }
    assert_eq!(n, 67);
}

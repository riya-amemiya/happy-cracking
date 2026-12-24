use crate::memmem::Finder;
use crate::{count, frequency, memchr, memchr2, memchr3, memrchr};

const LENGTHS: usize = 600;

struct Text(u64);

impl Text {
    fn byte(&mut self, alphabet: u8) -> u8 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        b'a' + (self.0 >> 32).to_le_bytes()[0] % alphabet
    }

    fn fill(&mut self, len: usize, alphabet: u8) -> Vec<u8> {
        (0..len).map(|_| self.byte(alphabet)).collect()
    }
}

fn first_of(hay: &[u8], set: &[u8]) -> Option<usize> {
    hay.iter().position(|b| set.contains(b))
}

fn place_of(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

#[test]
fn memchr_finds_a_byte_at_every_offset_of_every_length() {
    for len in 1..LENGTHS {
        for at in 0..len {
            let mut hay = vec![b'x'; len];
            hay[at] = b'y';
            hay[len - 1] = b'y';
            assert_eq!(memchr(b'y', &hay), Some(at), "length {len}");
        }
    }
}

#[test]
fn memchr_returns_none_when_the_byte_is_absent() {
    for len in 0..LENGTHS {
        assert_eq!(memchr(b'y', &vec![b'x'; len]), None, "length {len}");
    }
}

#[test]
fn memchr_finds_a_zero_byte_among_bytes_of_every_value() {
    let mut hay: Vec<u8> = (1..=255).cycle().take(1000).collect();
    hay[777] = 0;
    assert_eq!(memchr(0, &hay), Some(777));
}

#[test]
fn memchr_finds_a_byte_with_the_high_bit_next_to_its_neighbors() {
    for len in 1..LENGTHS {
        let mut hay = vec![0xff; len];
        hay[len / 2] = 0xfe;
        assert_eq!(memchr(0xfe, &hay), Some(len / 2), "length {len}");
        assert_eq!(memchr(0x7f, &hay), None, "length {len}");
    }
}

#[test]
fn memchr_reads_no_byte_outside_the_slice() {
    let mut buf = vec![b'x'; 700];
    for start in 0..16 {
        for len in 0..LENGTHS {
            buf[start + len] = b'y';
            assert_eq!(memchr(b'y', &buf[start..start + len]), None);
            buf[start + len] = b'x';
        }
    }
}

#[test]
fn memchr2_finds_the_first_of_two_bytes_like_a_byte_by_byte_scan() {
    let mut text = Text(0x9e37_79b9_7f4a_7c15);
    for len in 0..LENGTHS {
        for alphabet in [2, 8, 26] {
            let hay = text.fill(len, alphabet);
            assert_eq!(memchr2(b'b', b'c', &hay), first_of(&hay, b"bc"));
            assert_eq!(memchr2(b'y', b'z', &hay), first_of(&hay, b"yz"));
        }
    }
}

#[test]
fn memchr3_finds_the_first_of_three_bytes_like_a_byte_by_byte_scan() {
    let mut text = Text(0x2545_f491_4f6c_dd1d);
    for len in 0..LENGTHS {
        for alphabet in [3, 12, 26] {
            let hay = text.fill(len, alphabet);
            assert_eq!(memchr3(b'a', b'c', b'd', &hay), first_of(&hay, b"acd"));
            assert_eq!(memchr3(b'x', b'y', b'z', &hay), first_of(&hay, b"xyz"));
        }
    }
}

#[test]
fn memrchr_finds_a_byte_at_every_offset_of_every_length() {
    for len in 1..LENGTHS {
        for at in 0..len {
            let mut hay = vec![b'x'; len];
            hay[at] = b'y';
            hay[0] = b'y';
            assert_eq!(memrchr(b'y', &hay), Some(at), "length {len}");
        }
    }
}

#[test]
fn memchr_and_memrchr_find_a_byte_at_every_offset_of_every_alignment() {
    let mut buf = vec![b'x'; 400];
    for start in 0..64 {
        for len in [64, 65, 96, 127, 128, 129, 191, 192, 193, 255, 256, 257, 320] {
            for at in 0..len {
                buf[start + at] = b'y';
                let hay = &buf[start..start + len];
                assert_eq!(memchr(b'y', hay), Some(at), "start {start} length {len}");
                assert_eq!(memrchr(b'y', hay), Some(at), "start {start} length {len}");
                assert_eq!(
                    memchr2(b'z', b'y', hay),
                    Some(at),
                    "start {start} length {len}"
                );
                assert_eq!(
                    memchr3(b'z', b'w', b'y', hay),
                    Some(at),
                    "start {start} length {len}"
                );
                buf[start + at] = b'x';
            }
        }
    }
}

#[test]
fn memrchr_returns_none_when_the_byte_is_absent() {
    for len in 0..LENGTHS {
        assert_eq!(memrchr(b'y', &vec![b'x'; len]), None, "length {len}");
    }
}

#[test]
fn memrchr_finds_the_last_byte_like_a_byte_by_byte_scan() {
    let mut text = Text(0x0123_4567_89ab_cdef);
    for len in 0..LENGTHS {
        for alphabet in [2, 8, 26] {
            let hay = text.fill(len, alphabet);
            for n in *b"ahz" {
                assert_eq!(memrchr(n, &hay), hay.iter().rposition(|&b| b == n));
            }
        }
    }
}

#[test]
fn count_counts_each_place_of_a_byte_like_a_byte_by_byte_scan() {
    let mut text = Text(0xdead_beef_cafe_f00d);
    for len in 0..LENGTHS {
        for alphabet in [1, 4, 26] {
            let hay = text.fill(len, alphabet);
            for n in *b"acz" {
                let expected = hay.iter().map(|&b| usize::from(b == n)).sum::<usize>();
                assert_eq!(count(n, &hay), expected);
            }
        }
    }
}

#[test]
fn count_of_a_haystack_of_one_byte_is_its_length() {
    for len in [0, 1, 63, 64, 65, 16_319, 16_320, 16_321, 40_000] {
        assert_eq!(count(b'\n', &vec![b'\n'; len]), len);
    }
}

#[test]
fn frequency_ranks_a_space_above_letters_and_letters_above_control_bytes() {
    assert!(frequency(b' ') > frequency(b'e'));
    assert!(frequency(b'e') > frequency(b'z'));
    assert!(frequency(b'z') > frequency(0));
}

#[test]
fn frequency_of_an_upper_case_letter_is_a_tenth_of_its_lower_case_plus_one() {
    for upper in b'A'..=b'Z' {
        assert_eq!(
            frequency(upper),
            frequency(upper.to_ascii_lowercase()) / 10 + 1
        );
    }
}

#[test]
fn finder_finds_a_needle_like_a_scan_of_every_window() {
    let mut text = Text(0x5851_f42d_4c95_7f2d);
    for len in 0..LENGTHS {
        for alphabet in [2, 4, 26] {
            let hay = text.fill(len, alphabet);
            for needle_len in [1, 2, 3, 5, 8, 17, 40] {
                if needle_len > len {
                    break;
                }
                let at = len / 3;
                let needle = &hay[at.min(len - needle_len)..][..needle_len];
                assert_eq!(Finder::new(needle).find(&hay), place_of(&hay, needle));
            }
            let absent = text.fill(6, 26);
            assert_eq!(Finder::new(&absent).find(&hay), place_of(&hay, &absent));
        }
    }
}

#[test]
fn finder_finds_a_needle_at_the_end_of_every_length() {
    let needle = b"flag{n33dle}";
    for len in needle.len()..LENGTHS {
        let mut hay = vec![b'f'; len];
        hay[len - needle.len()..].copy_from_slice(needle);
        assert_eq!(
            Finder::new(needle).find(&hay),
            Some(len - needle.len()),
            "length {len}"
        );
    }
}

#[test]
fn finder_finds_a_needle_of_repeated_bytes_after_partial_matches() {
    let hay = b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab";
    assert_eq!(Finder::new(b"aaab").find(hay), Some(hay.len() - 4));
    assert_eq!(Finder::new(b"aaaaaaab").find(hay), Some(hay.len() - 8));
    assert_eq!(Finder::new(b"aaaac").find(hay), None);
}

#[test]
fn finder_finds_a_needle_after_a_haystack_where_every_other_place_is_a_candidate() {
    let needle = b"xyxyxyxyxyxyxyxyxyxz";
    for len in [1_000, 10_000] {
        let mut hay: Vec<u8> = b"xz".iter().copied().cycle().take(len).collect();
        assert_eq!(Finder::new(needle).find(&hay), None, "length {len}");
        hay.extend_from_slice(needle);
        assert_eq!(Finder::new(needle).find(&hay), Some(len), "length {len}");
    }
}

#[test]
fn finder_finds_a_long_needle_after_many_places_that_match_all_but_its_last_byte() {
    let mut needle = b"qz".repeat(500);
    needle.push(b'e');
    let mut hay = b"qz".repeat(5_000);
    assert_eq!(Finder::new(&needle).find(&hay), None);
    hay.push(b'e');
    assert_eq!(Finder::new(&needle).find(&hay), Some(9_000));
}

fn places_of(hay: &[u8], needle: &[u8], from: usize) -> Vec<usize> {
    hay.windows(needle.len())
        .enumerate()
        .skip(from)
        .filter(|(_, w)| *w == needle)
        .map(|(i, _)| i)
        .collect()
}

fn collect_many(finder: &Finder, hay: &[u8], mut at: usize, room: usize) -> Vec<usize> {
    let mut out = vec![0; room];
    let mut places = Vec::new();
    loop {
        let (k, done) = finder.find_many(hay, at, &mut out);
        if k == 0 {
            return places;
        }
        places.extend_from_slice(&out[..k]);
        at = done;
    }
}

#[test]
fn find_many_writes_every_place_of_a_needle_like_a_scan_of_every_window() {
    let mut text = Text(0x6a09_e667_f3bc_c908);
    for len in 0..LENGTHS {
        for alphabet in [2, 4, 26] {
            let hay = text.fill(len, alphabet);
            for needle_len in [1, 2, 3, 5, 8, 16, 17, 40] {
                if needle_len > len {
                    break;
                }
                let needle = &hay[(len / 3).min(len - needle_len)..][..needle_len];
                let finder = Finder::new(needle);
                for from in [0, len / 4] {
                    let expected = places_of(&hay, needle, from);
                    for room in [1, 3, 64] {
                        assert_eq!(collect_many(&finder, &hay, from, room), expected);
                    }
                }
            }
        }
    }
}

#[test]
fn find_many_writes_nothing_for_an_absent_needle() {
    let hay = vec![b'x'; 10_000];
    for needle in [&b"y"[..], b"xy", b"flag{absent}", b"xxxxxxxxxxxxxxxxxxxy"] {
        assert_eq!(
            collect_many(&Finder::new(needle), &hay, 0, 64),
            Vec::<usize>::new()
        );
    }
}

#[test]
fn find_many_writes_each_place_of_a_long_haystack_once() {
    let mut hay = vec![b'.'; 100_000];
    let places: Vec<usize> = (0..hay.len() - 4).step_by(997).collect();
    for &p in &places {
        hay[p..p + 4].copy_from_slice(b"flag");
    }
    assert_eq!(collect_many(&Finder::new(b"flag"), &hay, 0, 64), places);
    assert_eq!(collect_many(&Finder::new(b"f"), &hay, 0, 64), places);
}

#[test]
fn find_many_with_no_room_writes_nothing_and_stays_at_its_offset() {
    assert_eq!(Finder::new(b"ab").find_many(b"xxabxx", 1, &mut []), (0, 1));
}

#[test]
fn finder_with_an_empty_needle_matches_at_zero() {
    assert_eq!(Finder::new(b"").find(b""), Some(0));
    assert_eq!(Finder::new(b"").find(b"flag{}"), Some(0));
}

#[test]
fn finder_returns_none_for_a_needle_longer_than_the_haystack() {
    assert_eq!(Finder::new(b"flag{longer}").find(b"flag{"), None);
}

#[test]
fn finder_keeps_its_needle() {
    assert_eq!(Finder::new(b"flag{x}").needle(), b"flag{x}");
}

#[test]
fn a_clone_of_a_finder_finds_the_same_place() {
    let finder = Finder::new(b"needle");
    let hay = b"hay hay needle hay";
    assert_eq!(finder.clone().find(hay), finder.find(hay));
}

#[cfg(target_arch = "x86_64")]
#[test]
fn a_processor_without_avx2_gives_the_same_results() {
    crate::x86::NARROW.set(true);
    memchr_finds_a_byte_at_every_offset_of_every_length();
    memchr_returns_none_when_the_byte_is_absent();
    memchr_finds_a_zero_byte_among_bytes_of_every_value();
    memchr_finds_a_byte_with_the_high_bit_next_to_its_neighbors();
    memchr_reads_no_byte_outside_the_slice();
    memchr2_finds_the_first_of_two_bytes_like_a_byte_by_byte_scan();
    memchr3_finds_the_first_of_three_bytes_like_a_byte_by_byte_scan();
    memrchr_finds_a_byte_at_every_offset_of_every_length();
    memchr_and_memrchr_find_a_byte_at_every_offset_of_every_alignment();
    memrchr_returns_none_when_the_byte_is_absent();
    memrchr_finds_the_last_byte_like_a_byte_by_byte_scan();
    finder_finds_a_needle_like_a_scan_of_every_window();
    finder_finds_a_needle_at_the_end_of_every_length();
    finder_finds_a_needle_of_repeated_bytes_after_partial_matches();
    finder_finds_a_needle_after_a_haystack_where_every_other_place_is_a_candidate();
    finder_finds_a_long_needle_after_many_places_that_match_all_but_its_last_byte();
    find_many_writes_every_place_of_a_needle_like_a_scan_of_every_window();
    find_many_writes_nothing_for_an_absent_needle();
    find_many_writes_each_place_of_a_long_haystack_once();
    find_many_with_no_room_writes_nothing_and_stays_at_its_offset();
}

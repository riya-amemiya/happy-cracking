use crate::LANES;
use crate::buffer::oneshot_lanes;

pub(crate) fn run<W: Copy, const S: usize, const N: usize, const B: usize, const L: usize>(
    messages: [&[u8]; LANES],
    init: [W; S],
    length: impl Fn(&[u8]) -> [u8; L],
    words: impl Fn(&[u8; B]) -> [W; N],
    rounds: impl Fn(&mut [[W; LANES]; S], &[[W; LANES]; N]),
) -> Option<[[W; S]; LANES]> {
    let mut state = init.map(|word| [word; LANES]);
    let done = oneshot_lanes(messages, length, |blocks| {
        let loaded = blocks.map(&words);
        rounds(
            &mut state,
            &std::array::from_fn(|i| std::array::from_fn(|lane| loaded[lane][i])),
        );
    });
    done.then(|| std::array::from_fn(|lane| std::array::from_fn(|j| state[j][lane])))
}

pub(crate) fn single<W: Copy, const S: usize, const N: usize>(
    state: &mut [W; S],
    w: [W; N],
    rounds: impl Fn(&mut [[W; 1]; S], &[[W; 1]; N]),
) {
    let mut wide = state.map(|word| [word]);
    rounds(&mut wide, &w.map(|word| [word]));
    *state = wide.map(|[word]| word);
}

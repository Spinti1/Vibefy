use spotifast::vis::AudioTap;
#[test]
fn window_into_preserves_padding_lag_wraparound_and_clear() {
    let tap = AudioTap::new();
    let mut reference = std::collections::VecDeque::new();
    for batch in [0, 1, 511, 22050, 32000, 990] {
        let input: Vec<f64> = (0..batch * 2).map(|i| (i as f64 * 0.1).sin()).collect();
        tap.push(&input, 0.7);
        for frame in input.chunks_exact(2) {
            if reference.len() == 22050 {
                reference.pop_front();
            }
            reference.push_back((frame[0] + frame[1]) as f32 / 2.0 * 0.7);
        }
        for count in [0, 1, 512, 2240, 25000] {
            for lag in [0, 99, 8820, 25000, usize::MAX] {
                let end = reference.len().saturating_sub(lag);
                let start = end.saturating_sub(count);
                let mut expected = vec![0.0; count - (end - start)];
                expected.extend(reference.range(start..end));
                let mut actual = vec![f32::NAN; count];
                tap.window_into(&mut actual, lag);
                assert_eq!(actual, expected);
            }
        }
    }
    tap.clear();
    let mut actual = [1.0; 512];
    tap.window_into(&mut actual, 0);
    assert_eq!(actual, [0.0; 512]);
}

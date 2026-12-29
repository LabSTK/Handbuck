//! The longest run of values that rise: what two lists have in the same order.

/// The places of a longest subsequence of `values` that rises strictly, in ascending order.
/// The values need not be neighbours. Of several that are equally long, the same one is given
/// for the same values.
pub(crate) fn longest_rising(values: &[usize]) -> Vec<usize> {
    // `tails[length - 1]` is the place of the smallest value that ends a rising run of that
    // length; `before[place]` is the place that comes before it in such a run.
    let mut tails: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = Vec::with_capacity(values.len());
    for (place, value) in values.iter().enumerate() {
        let length = tails.partition_point(|tail| values[*tail] < *value);
        before.push(length.checked_sub(1).map(|shorter| tails[shorter]));
        if length == tails.len() {
            tails.push(place);
        } else {
            tails[length] = place;
        }
    }
    let mut run = Vec::with_capacity(tails.len());
    let mut at = tails.last().copied();
    while let Some(place) = at {
        run.push(place);
        at = before[place];
    }
    run.reverse();
    run
}

#[cfg(test)]
mod tests {
    use super::longest_rising;

    /// Protects the comparison of block lists and the difference of two texts, which both
    /// stand on this: the run rises, is as long as any, and is given by its places.
    #[test]
    fn the_longest_rising_run_is_found() {
        assert_eq!(longest_rising(&[]), Vec::<usize>::new());
        assert_eq!(longest_rising(&[7]), vec![0]);
        assert_eq!(longest_rising(&[5, 1, 2, 3, 4, 0]), vec![1, 2, 3, 4]);
        assert_eq!(longest_rising(&[3, 2, 1]).len(), 1);
        assert_eq!(longest_rising(&[1, 3, 2, 4]).len(), 3);
        let values = [9, 1, 8, 2, 7, 3, 6, 4, 5];
        let run = longest_rising(&values);
        assert_eq!(run.len(), 5);
        assert!(
            run.windows(2)
                .all(|pair| pair[0] < pair[1] && values[pair[0]] < values[pair[1]])
        );
    }
}

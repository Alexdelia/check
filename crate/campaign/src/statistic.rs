const HALF: usize = 50;
const PERCENT: usize = 100;

pub(crate) fn mean(number_list: &[u64]) -> Option<u64> {
	let count = u64::try_from(number_list.len()).ok()?;
	number_list
		.iter()
		.copied()
		.fold(0_u64, u64::saturating_add)
		.checked_div(count)
}

pub(crate) fn median(number_list: &[u64]) -> Option<u64> {
	percentile(number_list, HALF)
}

pub(crate) fn percentile(number_list: &[u64], percent: usize) -> Option<u64> {
	let mut sorted = number_list.to_vec();
	sorted.sort_unstable();
	let rank = sorted
		.len()
		.saturating_mul(percent)
		.div_ceil(PERCENT)
		.max(1);
	sorted.get(rank.checked_sub(1)?).copied()
}

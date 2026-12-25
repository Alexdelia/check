const SMALLEST_JUDGED: usize = 100;

pub(crate) fn is_lossy(judged: &[u8], content: &[u8]) -> bool {
	let before = visible(judged);
	let after = visible(content);
	let is_mostly_gone =
		before.len() >= SMALLEST_JUDGED && after.len() < before.len().div_euclid(2);
	is_mostly_gone || is_cut(&before, &after)
}

fn is_cut(before: &[u8], after: &[u8]) -> bool {
	before.strip_prefix(after).is_some_and(|gone| {
		gone.iter()
			.any(|byte| byte.is_ascii_alphanumeric() || !byte.is_ascii())
	})
}

fn visible(content: &[u8]) -> Vec<u8> {
	content
		.iter()
		.copied()
		.filter(|byte| !byte.is_ascii_whitespace())
		.collect()
}

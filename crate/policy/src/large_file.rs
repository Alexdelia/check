use crate::violation::Violation;

pub(crate) fn judge(content: &[u8], limit: u64) -> Vec<Violation> {
	let size = u64::try_from(content.len()).unwrap_or(u64::MAX);
	if size <= limit {
		return Vec::new();
	}
	vec![Violation::on_line(
		1,
		format!("{size} bytes, limit {limit}"),
	)]
}

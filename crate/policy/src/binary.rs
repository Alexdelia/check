const INSPECTED_LEN: usize = 8000;

#[must_use]
pub fn is_binary(content: &[u8]) -> bool {
	content.get(..INSPECTED_LEN).unwrap_or(content).contains(&0)
}

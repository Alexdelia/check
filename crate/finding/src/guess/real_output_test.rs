use crate::test_support::{guessed, sample};

#[test]
fn default_output_of_real_tools_is_read() {
	let shown: Vec<String> = sample::DEFAULT_LIST
		.iter()
		.flat_map(|(name, text)| [vec![format!("== {name}")], guessed(text)].concat())
		.collect();
	assert_eq!(shown.join("\n"), sample::DEFAULT_READING.trim_end());
}

const BAR: char = '|';

pub(crate) fn source_excerpt(trace: &str) -> Vec<&str> {
	let line_list: Vec<&str> = trace.lines().collect();
	line_list
		.split(|line| !is_source(line))
		.rfind(|block| !block.is_empty())
		.map_or_default(<[&str]>::to_vec)
}

fn is_source(line: &str) -> bool {
	line.trim_start()
		.trim_start_matches(|letter: char| letter.is_ascii_digit())
		.starts_with(BAR)
}

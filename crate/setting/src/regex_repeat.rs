use crate::regex_reader::RegexReader;

const DECIMAL: u32 = 10;

pub(crate) fn repeat_range(reader: &mut RegexReader<'_>) -> Result<Option<String>, String> {
	let mut ahead = reader.clone();
	if ahead.peek() == Some('}') {
		return Ok(None);
	}
	let least = ahead.digits(usize::MAX, DECIMAL);
	let is_open = ahead.take(',');
	let most = ahead.digits(usize::MAX, DECIMAL);
	if !ahead.take('}') {
		return Ok(None);
	}
	*reader = ahead;
	let bound = |text: &str| text.parse::<u32>().ok();
	if let (Some(start), Some(end)) = (bound(&least), bound(&most))
		&& start > end
	{
		return Err(format!(
			"holds '{{{least},{most}}}', which ends before it starts"
		));
	}
	let start = if least.is_empty() { "0" } else { &least };
	Ok(Some(if is_open {
		format!("{{{start},{most}}}")
	} else {
		format!("{{{start}}}")
	}))
}

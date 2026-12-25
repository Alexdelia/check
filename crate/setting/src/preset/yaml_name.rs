const COMMENT_START: &str = " #";
const FLOW_END_LIST: [char; 2] = [',', '}'];
const ITEM_START: &str = "- ";
const KEY_END: char = ':';
const QUOTE_LIST: [char; 2] = ['"', '\''];
const STRANGE_START_LIST: [char; 11] = ['!', '%', '&', '*', '>', '?', '@', '[', '`', '{', '|'];

pub(super) fn named_list(text: &str, key: &str) -> Option<Vec<String>> {
	let plain: Vec<&str> = text.lines().map(without_comment).collect();
	let mut found = Vec::new();
	for rest in plain.join("\n").split(key).skip(1) {
		let value = rest
			.trim_start_matches(QUOTE_LIST)
			.trim_start_matches(' ')
			.strip_prefix(KEY_END)?;
		found.extend(value_list(value.trim_start_matches(' '))?);
	}
	Some(found)
}

fn block_list(line_list: &str) -> Option<Vec<String>> {
	let item_list: Vec<String> = line_list
		.lines()
		.map(str::trim)
		.filter(|line| !line.is_empty())
		.map_while(|line| line.strip_prefix(ITEM_START))
		.map(scalar)
		.collect::<Option<_>>()?;
	(!item_list.is_empty()).then_some(item_list)
}

fn flow_list(text: &str) -> Option<Vec<String>> {
	let (list, _) = text.split_once(']')?;
	list.split(',')
		.map(str::trim)
		.filter(|item| !item.is_empty())
		.map(scalar)
		.collect()
}

fn scalar(text: &str) -> Option<String> {
	let plain = text.trim();
	for quote in QUOTE_LIST {
		if let Some(rest) = plain.strip_prefix(quote) {
			return rest
				.strip_suffix(quote)
				.filter(|inner| !inner.contains(['\\', quote]))
				.map(str::to_owned);
		}
	}
	(!plain.is_empty() && !plain.starts_with(STRANGE_START_LIST)).then(|| plain.to_owned())
}

fn value_list(value: &str) -> Option<Vec<String>> {
	if let Some(list) = value.strip_prefix('[') {
		return flow_list(list);
	}
	let (first, rest) = value.split_once('\n').unwrap_or((value, ""));
	if first.trim().is_empty() {
		return block_list(rest);
	}
	let single = first.split(FLOW_END_LIST).next()?;
	Some(vec![scalar(single)?])
}

fn without_comment(line: &str) -> &str {
	if line.trim_start().starts_with('#') {
		return "";
	}
	line.split_once(COMMENT_START)
		.map_or(line, |(before, _)| before)
}

const CARRIAGE_RETURN: u8 = b'\r';
const LINE_FEED: u8 = b'\n';

pub(crate) fn has_crlf(content: &[u8]) -> bool {
	content
		.array_windows()
		.any(|pair: &[u8; 2]| *pair == [CARRIAGE_RETURN, LINE_FEED])
}

pub(crate) fn is_wholly_crlf(content: &[u8]) -> bool {
	has_crlf(content) && with_crlf(content) == content
}

pub(crate) fn with_crlf(content: &[u8]) -> Vec<u8> {
	with_lf(content)
		.into_iter()
		.flat_map(|byte| {
			(byte == LINE_FEED)
				.then_some(CARRIAGE_RETURN)
				.into_iter()
				.chain([byte])
		})
		.collect()
}

pub(crate) fn with_lf(content: &[u8]) -> Vec<u8> {
	let next_list = content.iter().skip(1).map(Some).chain([None]);
	content
		.iter()
		.zip(next_list)
		.filter(|(byte, next)| !(**byte == CARRIAGE_RETURN && *next == Some(&LINE_FEED)))
		.map(|(byte, _)| *byte)
		.collect()
}

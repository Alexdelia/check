pub(crate) fn number_before(line: &str, word: &str) -> Option<u64> {
	let (before, _) = line.split_once(word)?;
	before
		.rsplit(|character: char| !character.is_ascii_digit())
		.next()?
		.parse()
		.ok()
}

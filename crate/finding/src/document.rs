use serde::Deserialize as _;
use serde::de::DeserializeOwned;
use serde_json::Deserializer;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece<'text, D> {
	Document(D),
	Line(&'text str),
}

pub(crate) fn piece_list<D>(text: &str) -> Vec<Piece<'_, D>>
where
	D: DeserializeOwned,
{
	let mut piece_list = Vec::new();
	let mut rest = text;
	while !rest.is_empty() {
		if let Some((document, after)) = read_document(rest) {
			piece_list.push(Piece::Document(document));
			rest = after;
		} else {
			let (line, after) = rest.split_once('\n').unwrap_or((rest, ""));
			piece_list.push(Piece::Line(line));
			rest = after;
		}
	}
	piece_list
}

pub(crate) fn position<'json, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
	D: serde::Deserializer<'json>,
{
	let number = Option::<serde_json::Number>::deserialize(deserializer)?;
	Ok(number
		.and_then(|found| found.as_u64())
		.and_then(|found| u32::try_from(found).ok())
		.filter(|found| *found > 0))
}

fn read_document<D>(text: &str) -> Option<(D, &str)>
where
	D: DeserializeOwned,
{
	if !text.trim_start_matches([' ', '\t']).starts_with(['{', '[']) {
		return None;
	}
	let mut stream = Deserializer::from_str(text).into_iter::<D>();
	let document = stream.next()?.ok()?;
	let after = text.get(stream.byte_offset()..)?;
	let line_end = after.trim_start_matches([' ', '\t']);
	Some((document, line_end.strip_prefix('\n').unwrap_or(line_end)))
}

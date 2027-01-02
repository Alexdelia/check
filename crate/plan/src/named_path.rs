use std::path::Path;

const NAMED_LIMIT: usize = 5;

pub fn named_path_list<'path, L, P>(path_list: L, separator: &str) -> String
where
	L: IntoIterator<Item = &'path P>,
	P: AsRef<Path> + ?Sized + 'path,
{
	let mut rest = path_list.into_iter();
	let named = rest
		.by_ref()
		.take(NAMED_LIMIT)
		.map(|path| path.as_ref().display().to_string())
		.collect::<Vec<_>>()
		.join(separator);
	match rest.count() {
		0 => named,
		count => format!("{named} +{count}"),
	}
}

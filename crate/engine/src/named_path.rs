use std::path::PathBuf;

const NAMED_LIMIT: usize = 5;

pub(crate) fn named_path_list<'path, L>(path_list: L, separator: &str) -> String
where
	L: IntoIterator<Item = &'path PathBuf>,
{
	let mut rest = path_list.into_iter();
	let named = rest
		.by_ref()
		.take(NAMED_LIMIT)
		.map(|path| path.display().to_string())
		.collect::<Vec<_>>()
		.join(separator);
	match rest.count() {
		0 => named,
		count => format!("{named} +{count}"),
	}
}

const OWN: &str = include_str!("../Cargo.toml");
const WORKSPACE: &str = include_str!("../../../Cargo.toml");

fn table<'text>(manifest: &'text str, header: &str) -> Vec<&'text str> {
	manifest
		.lines()
		.skip_while(|line| *line != header)
		.skip(1)
		.take_while(|line| !line.is_empty())
		.collect()
}

#[test]
fn only_unsafe_code_is_let_through_here() {
	let mut difference_list = Vec::new();
	for tool in ["cargo", "clippy", "rust"] {
		let own = table(OWN, &format!("[lints.{tool}]"));
		let workspace = table(WORKSPACE, &format!("[workspace.lints.{tool}]"));
		assert!(!workspace.is_empty(), "{tool}");
		assert_eq!(own.len(), workspace.len(), "{tool}");
		difference_list.extend(
			own.into_iter()
				.zip(workspace)
				.filter(|pair| pair.0 != pair.1),
		);
	}
	assert_eq!(
		difference_list,
		[("unsafe_code = \"allow\"", "unsafe_code = \"forbid\"")]
	);
}

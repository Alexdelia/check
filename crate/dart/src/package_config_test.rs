use std::path::Path;

use crate::PackageConfig;

const CONFIG: &str = r#"{"configVersion": 2, "packages": [
	{"name": "app", "rootUri": "../", "packageUri": "lib/", "languageVersion": "3.8"},
	{"name": "bare", "rootUri": "../pkg/bare"},
	{"name": "far", "rootUri": "file:///cache/far%20away-1.0.0", "packageUri": "lib/"},
	{"name": "near", "rootUri": "file:///work/pkg/near", "packageUri": "lib/"},
	{"name": "sibling", "rootUri": "../../../sibling", "packageUri": "lib/"}
]}"#;
const GRAPH: &str = r#"{"roots": ["app"], "packages": [
	{"name": "app", "dependencies": ["far"], "devDependencies": []},
	{"name": "far", "dependencies": ["middle"]},
	{"name": "middle", "dependencies": ["near", "far"]},
	{"name": "near", "dependencies": []},
	{"name": "sibling", "dependencies": ["lost"]}
]}"#;

fn config(graph: Option<&str>) -> PackageConfig {
	PackageConfig::parse(CONFIG, graph, Path::new("tool"), &[Path::new("/work")]).unwrap()
}

#[test]
fn package_has_a_place_in_the_project_or_outside() {
	let config = config(None);
	for (name, expected) in [
		("app", "tool/lib"),
		("bare", "tool/pkg/bare"),
		("far", "/cache/far away-1.0.0/lib"),
		("near", "pkg/near/lib"),
		("sibling", "../sibling/lib"),
	] {
		assert_eq!(config.library(name), Some(Path::new(expected)), "{name}");
	}
	assert_eq!(config.library("lost"), None);
	assert_eq!(
		config.folder_of(Path::new("tool/pkg/bare/a")),
		Path::new("tool/pkg/bare")
	);
	assert_eq!(config.folder_of(Path::new("tool/x")), Path::new("tool"));
	assert_eq!(config.folder_of(Path::new("x")), Path::new(""));
}

#[test]
fn outside_package_reaches_what_its_graph_says() {
	let all = ["tool/lib", "tool/pkg/bare", "pkg/near/lib"].map(Path::new);
	assert_eq!(config(None).project_library_list("far"), all);
	assert_eq!(config(Some("{")).project_library_list("far"), all);
	let known = config(Some(GRAPH));
	assert_eq!(
		known.project_library_list("far"),
		[Path::new("pkg/near/lib")]
	);
	assert_eq!(known.project_library_list("sibling"), all);
}

#[test]
fn unreadable_configuration_is_told() {
	for text in [
		"",
		"{}",
		r#"{"packages": [{"name": "a", "rootUri": "http://a/"}]}"#,
	] {
		let found = PackageConfig::parse(text, None, Path::new(""), &[]);
		assert!(found.is_none(), "{text}");
	}
}

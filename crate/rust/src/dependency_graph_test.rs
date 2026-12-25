use crate::dependency_graph::DependencyGraph;

fn graph(json: &str) -> DependencyGraph {
	serde_json::from_str(json).unwrap()
}

#[test]
fn nearest_wanted_packages_are_found_behind_others() {
	let graph = graph(
		r#"{"nodes":[
		{"id":"a","dependencies":["far","b"]},
		{"id":"b","dependencies":["c"]},
		{"id":"c","dependencies":[]},
		{"id":"d","dependencies":[]},
		{"id":"far","dependencies":["far","further"]},
		{"id":"further","dependencies":["d","far"]}]}"#,
	);
	let mut found = graph.nearest_list("a", |id| id.len() == 1);
	found.sort_unstable();
	assert_eq!(found, ["b", "d"]);
	assert_eq!(graph.nearest_list("unknown", |_| true), Vec::<&str>::new());
}

#[test]
fn metadata_without_a_graph_has_no_edge() {
	assert_eq!(
		graph("null").nearest_list("a", |_| true),
		Vec::<&str>::new()
	);
}

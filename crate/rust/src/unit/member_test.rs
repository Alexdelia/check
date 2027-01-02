use crate::{MemberDepth, Membership};

const METADATA: &str = r#"{
	"packages": [
		{"id": "app", "name": "app", "manifest_path": "/w/app/Cargo.toml", "source": null, "targets": [{"kind": ["lib"]}]},
		{"id": "plain", "name": "plain", "manifest_path": "/w/plain/Cargo.toml", "source": null, "targets": [{"kind": ["lib"]}]},
		{"id": "built", "name": "built", "manifest_path": "/w/built/Cargo.toml", "source": null, "targets": [{"kind": ["lib"]}, {"kind": ["custom-build"]}]},
		{"id": "near", "name": "near", "manifest_path": "/r/near/Cargo.toml", "source": "registry", "targets": [{"kind": ["lib"]}]},
		{"id": "derive", "name": "derive", "manifest_path": "/r/derive/Cargo.toml", "source": "registry", "targets": [{"kind": ["proc-macro"]}]}
	],
	"resolve": {"nodes": [
		{"id": "app", "deps": [{"pkg": "near"}]},
		{"id": "near", "deps": [{"pkg": "derive"}]},
		{"id": "plain", "deps": []},
		{"id": "built", "deps": []},
		{"id": "derive", "deps": []}
	]},
	"workspace_members": ["app", "plain", "built"],
	"workspace_root": "/w"
}"#;

#[test]
fn member_runs_code_by_its_script_or_by_a_macro_it_reaches() {
	let found: Vec<(String, bool)> = Membership::read(METADATA.as_bytes())
		.unwrap()
		.member_list
		.into_iter()
		.map(|member| (member.name, member.runs_code))
		.collect();

	assert_eq!(
		found,
		[
			("app".to_owned(), true),
			("plain".to_owned(), false),
			("built".to_owned(), true),
		]
	);
}

#[test]
fn graph_is_asked_for_only_when_it_is_needed() {
	assert!(MemberDepth::Name.argument_list().contains(&"--no-deps"));
	assert!(!MemberDepth::Graph.argument_list().contains(&"--no-deps"));
	assert_eq!(Membership::read(b"no json"), None);
}

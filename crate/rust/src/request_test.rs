use crate::test_support::Project;

#[test]
fn debug_output_never_shows_the_environment() {
	let mut project = Project::new();
	project.env_list = vec![
		("TOKEN".into(), "secret".into()),
		("TOKEN".into(), "last".into()),
	];
	project.with_request(|request| {
		let shown = format!("{request:?}");
		assert!(shown.starts_with("TestRequest { argument_list: [\"--workspace\"], "));
		assert!(shown.contains("slot: 3"));
		assert!(!shown.contains("TOKEN"));
		assert_eq!(request.variable("TOKEN"), Some(&"last".into()));
		assert_eq!(request.variable("OTHER"), None);
	});
}

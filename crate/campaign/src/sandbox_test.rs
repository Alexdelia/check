use crate::place::EnvironmentMap;
use crate::sandbox::refused_outside;
use crate::test_support::plan;

#[test]
fn code_of_somebody_else_runs_in_a_sandbox_of_its_image_only() {
	let own = plan("cargo");
	let mut foreign = own.clone();
	foreign.image = "rust".to_owned();
	let outside = EnvironmentMap::new();
	let inside = |image: &str| EnvironmentMap::from([("CAMPAIGN_SANDBOX".into(), image.into())]);
	assert_eq!(refused_outside(&own, &outside), Ok(()));
	assert_eq!(refused_outside(&foreign, &inside("rust")), Ok(()));
	for environment in [outside, inside("python"), inside("")] {
		let refused = refused_outside(&foreign, &environment).unwrap_err();
		assert_eq!(refused.exit(), 64);
		assert!(
			refused.to_string().contains("CAMPAIGN_SANDBOX=rust"),
			"{refused}"
		);
	}
}

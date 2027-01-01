use serde::Deserialize;

#[derive(Debug, Deserialize, Eq, PartialEq)]
pub(super) struct StatixConfig {
	disabled: Option<Vec<String>>,
	ignore: Option<Vec<String>>,
}

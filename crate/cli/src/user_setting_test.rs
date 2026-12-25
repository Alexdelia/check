use std::path::Path;
use std::time::Duration;

use cli_core::config::{ConfigError, Schema};
use toml::from_str;

use crate::user_setting::UserSetting;

fn raw(text: &str) -> <UserSetting as Schema>::Raw {
	from_str(text).expect("not a setting")
}

fn resolved(text: &str) -> Result<UserSetting, ConfigError> {
	UserSetting::resolve(raw(text), Path::new("config.toml"), &())
}

#[test]
fn an_empty_file_is_the_default() {
	assert_eq!(resolved("").ok(), Some(UserSetting::default()));
	assert_eq!(
		UserSetting::default(),
		UserSetting {
			cache_retention: Duration::from_hours(720),
			job_count: None,
			retention: Duration::from_hours(48),
		}
	);
}

#[test]
fn every_key_is_read() {
	assert_eq!(
		resolved("[run]\njobs = 3\nretention = \"24h\"\n[cache]\nretention = \"7d\"\n").ok(),
		Some(UserSetting {
			cache_retention: Duration::from_hours(168),
			job_count: Some(3),
			retention: Duration::from_hours(24),
		})
	);
}

#[test]
fn a_value_out_of_range_names_its_key() {
	for (text, wanted) in [
		("[run]\njobs = 0\n", "run.jobs"),
		("[run]\njobs = -1\n", "run.jobs"),
		("[run]\njobs = 99999999999\n", "run.jobs"),
		("[run]\nretention = \"0s\"\n", "run.retention"),
		("[cache]\nretention = \"never\"\n", "cache.retention"),
	] {
		let error = resolved(text).expect_err(text);
		assert!(format!("{error:?}").contains(wanted), "{error:?}");
	}
}

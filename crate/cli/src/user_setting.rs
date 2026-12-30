use std::num::NonZero;
use std::path::Path;
use std::thread::available_parallelism;
use std::time::Duration;

use app::Environment;
use cli_core::config::validator::duration;
use cli_core::config::{ConfigEnv, ConfigError, Schema, format_duration, load};
use serde::Deserialize;
use toml::Value;
use ui::prose;

const CACHE_RETENTION: Duration = Duration::from_hours(720);
const CACHE_RETENTION_KEY: &str = "cache.retention";
const JOB_KEY: &str = "run.jobs";
const RETENTION: Duration = Duration::from_hours(48);
const RETENTION_KEY: &str = "run.retention";
const SHORTEST: Duration = Duration::from_hours(1);
const LONGEST: Duration = Duration::from_hours(87_600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UserSetting {
	pub cache_retention: Duration,
	pub job_count: Option<u32>,
	pub retention: Duration,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct RawSetting {
	cache: RawCache,
	run: RawRun,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct RawCache {
	retention: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct RawRun {
	jobs: Option<i64>,
	retention: Option<String>,
}

impl UserSetting {
	pub(crate) fn of(env: &Environment) -> Result<Self, ConfigError> {
		match load::<Self>(env.app, &ConfigEnv::from(env), &()) {
			Ok(loaded) => Ok(loaded.config),
			Err(ConfigError::NoLocation) => Ok(Self::default()),
			Err(error) => Err(error),
		}
	}
}

impl Default for UserSetting {
	fn default() -> Self {
		Self {
			cache_retention: CACHE_RETENTION,
			job_count: None,
			retention: RETENTION,
		}
	}
}

impl Schema for UserSetting {
	type Env = ();
	type Raw = RawSetting;

	fn default_entry_list(_schema_env: &()) -> Vec<(&'static str, Value)> {
		Self::default().entry_list()
	}

	fn entry_list(&self) -> Vec<(&'static str, Value)> {
		let job_count = self.job_count.unwrap_or_else(core_count);
		vec![
			(JOB_KEY, Value::Integer(i64::from(job_count))),
			(
				RETENTION_KEY,
				Value::String(format_duration(self.retention)),
			),
			(
				CACHE_RETENTION_KEY,
				Value::String(format_duration(self.cache_retention)),
			),
		]
	}

	fn resolve(raw: RawSetting, file: &Path, _schema_env: &()) -> Result<Self, ConfigError> {
		let limited = |key: &'static str, given: Option<String>, default: Duration| {
			given.map_or(Ok(default), |text| {
				duration(file, key, &text, SHORTEST, LONGEST)
			})
		};
		Ok(Self {
			cache_retention: limited(CACHE_RETENTION_KEY, raw.cache.retention, CACHE_RETENTION)?,
			job_count: raw
				.run
				.jobs
				.map(|given| job_count(file, given))
				.transpose()?,
			retention: limited(RETENTION_KEY, raw.run.retention, RETENTION)?,
		})
	}
}

fn core_count() -> u32 {
	available_parallelism()
		.ok()
		.and_then(|count| u32::try_from(NonZero::get(count)).ok())
		.unwrap_or(1)
}

fn job_count(file: &Path, given: i64) -> Result<u32, ConfigError> {
	u32::try_from(given)
		.ok()
		.filter(|&count| count > 0)
		.ok_or_else(|| ConfigError::Invalid {
			expected: prose!("a number over 0"),
			file: file.to_path_buf(),
			key: JOB_KEY,
			value: given.to_string(),
		})
}

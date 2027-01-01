use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::machine_failure::is_machine_failure;
use crate::{Severity, stored_path};

#[derive(Clone, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub struct Finding {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub code: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub column: Option<u32>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub detail: Option<String>,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub is_guess: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub is_machine: bool,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub is_repairable: bool,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub line: Option<u32>,
	pub message: String,
	#[serde(default, skip_serializing_if = "Option::is_none", with = "stored_path")]
	pub path: Option<PathBuf>,
	pub severity: Severity,
}

impl Finding {
	#[must_use]
	pub fn at<P>(self, path: P) -> Self
	where
		P: Into<PathBuf>,
	{
		Self {
			path: Some(path.into()),
			..self
		}
	}

	#[must_use]
	pub fn coded<C>(self, code: C) -> Self
	where
		C: Into<String>,
	{
		Self {
			code: Some(code.into()),
			..self
		}
	}

	#[must_use]
	pub fn column(self, column: u32) -> Self {
		Self {
			column: Some(column),
			..self
		}
	}

	#[must_use]
	pub fn detailed<D>(self, detail: D) -> Self
	where
		D: Into<String>,
	{
		Self {
			detail: Some(detail.into()),
			..self
		}
	}

	#[must_use]
	pub fn error<M>(message: M) -> Self
	where
		M: Into<String>,
	{
		Self {
			message: message.into(),
			..Self::default()
		}
	}

	#[must_use]
	pub fn is_machine_failure(&self) -> bool {
		is_machine_failure(self)
	}

	#[must_use]
	pub fn line(self, line: u32) -> Self {
		Self {
			line: Some(line),
			..self
		}
	}

	#[must_use]
	pub fn place(&self) -> String {
		let Some(path) = self.path.as_ref().map(|path| path.display()) else {
			return String::new();
		};
		match (self.line, self.column) {
			(Some(line), Some(column)) => format!("{path}:{line}:{column}"),
			(Some(line), None) => format!("{path}:{line}"),
			(None, _) => format!("{path}"),
		}
	}

	#[must_use]
	pub fn warning<M>(message: M) -> Self
	where
		M: Into<String>,
	{
		Self {
			message: message.into(),
			severity: Severity::Warning,
			..Self::default()
		}
	}
}

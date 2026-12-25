use std::collections::HashMap;

use serde::Deserialize;

use crate::document::position;

#[derive(Debug, Deserialize)]
pub(crate) struct Artifact {
	pub location: Option<ArtifactLocation>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArtifactChange {
	pub artifact_location: Option<ArtifactLocation>,
	#[serde(default)]
	pub replacements: Vec<Change>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArtifactLocation {
	pub index: Option<i64>,
	pub uri: Option<String>,
	pub uri_base_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Change {
	pub deleted_region: Region,
	pub inserted_content: Option<Message>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Configuration {
	pub level: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct Driver {
	#[serde(default)]
	pub rules: Vec<Rule>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Fix {
	#[serde(default)]
	pub artifact_changes: Vec<ArtifactChange>,
	pub description: Option<Message>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Invocation {
	pub execution_successful: Option<bool>,
	#[serde(default)]
	pub tool_configuration_notifications: Vec<Notification>,
	#[serde(default)]
	pub tool_execution_notifications: Vec<Notification>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Location {
	pub physical_location: Option<PhysicalLocation>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Notification {
	pub level: Option<String>,
	pub message: Message,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PhysicalLocation {
	pub artifact_location: Option<ArtifactLocation>,
	pub region: Option<Region>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Region {
	#[serde(default, deserialize_with = "position")]
	pub end_column: Option<u32>,
	#[serde(default, deserialize_with = "position")]
	pub end_line: Option<u32>,
	#[serde(default, deserialize_with = "position")]
	pub start_column: Option<u32>,
	#[serde(default, deserialize_with = "position")]
	pub start_line: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Rule {
	pub default_configuration: Option<Configuration>,
	pub id: String,
	#[serde(default)]
	pub message_strings: HashMap<String, Message>,
	pub short_description: Option<Message>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Run {
	pub artifacts: Option<Vec<Artifact>>,
	#[serde(default)]
	pub invocations: Vec<Invocation>,
	#[serde(default)]
	pub original_uri_base_ids: HashMap<String, ArtifactLocation>,
	#[serde(default)]
	pub results: Option<Vec<SarifResult>>,
	#[serde(default)]
	pub tool: Tool,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Sarif {
	pub runs: Vec<Run>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SarifResult {
	#[serde(default)]
	pub fixes: Vec<Fix>,
	pub kind: Option<String>,
	pub level: Option<String>,
	#[serde(default)]
	pub locations: Vec<Location>,
	#[serde(default)]
	pub message: Message,
	pub rule_id: Option<String>,
	pub rule_index: Option<i64>,
	#[serde(default)]
	pub suppressions: Option<Vec<Suppression>>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Suppression {
	pub status: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct Message {
	#[serde(default)]
	pub arguments: Vec<String>,
	pub id: Option<String>,
	pub markdown: Option<String>,
	pub text: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct Tool {
	#[serde(default)]
	pub driver: Driver,
}

impl Message {
	pub(crate) fn content(&self) -> Option<&str> {
		self.text
			.as_deref()
			.filter(|text| !text.is_empty())
			.or(self.markdown.as_deref())
	}
}

impl Region {
	pub(crate) fn end(&self) -> (u32, u32) {
		let (line, column) = self.start();
		(
			self.end_line.unwrap_or(line),
			self.end_column.unwrap_or(column),
		)
	}

	pub(crate) fn start(&self) -> (u32, u32) {
		(self.start_line.unwrap_or(1), self.start_column.unwrap_or(1))
	}
}

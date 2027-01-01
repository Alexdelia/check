use std::path::Path;

use crate::byte_text;
use crate::replacement::{self, Replacement};
use crate::report::Report;
use crate::tool::sarif_document::{
	Fix, Invocation, Message, Notification, Region, Rule, Run, Sarif, SarifResult,
};
use crate::tool::{Output, json, sarif_location};
use crate::uri::{decoded, file_path};
use crate::{Finding, Parsed, Severity};

const HARMLESS_LEVEL_LIST: [&str; 2] = ["none", "note"];
const INCOMPLETE: &str = "the tool says that it did not complete";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Address {
	RawPath,
	Uri,
}

struct Reader<'run> {
	address: Address,
	run: &'run Run,
}

impl<'run> Reader<'run> {
	fn finding(&self, result: &SarifResult) -> Finding {
		let rule = self.rule(result);
		let place = result
			.locations
			.iter()
			.find_map(|location| location.physical_location.as_ref());
		let region = place.and_then(|physical| physical.region.as_ref());
		let finding = Finding {
			code: result
				.rule_id
				.clone()
				.or_else(|| rule.map(|known| known.id.clone())),
			column: region.and_then(|found| found.start_column),
			line: region.and_then(|found| found.start_line),
			path: place
				.and_then(|physical| physical.artifact_location.as_ref())
				.and_then(|artifact| match self.address {
					Address::RawPath => sarif_location::raw_path(self.run, artifact),
					Address::Uri => sarif_location::path(self.run, artifact),
				}),
			severity: severity(result, rule),
			..Finding::error(message(&result.message, rule))
		};
		let detail = result
			.fixes
			.iter()
			.map(|fix| self.suggestion(fix, &finding))
			.collect::<Vec<_>>()
			.join("\n");
		finding.detailed(detail)
	}

	fn read(&self, report: &mut Report) {
		for result in self.run.results.iter().flatten() {
			let finding = self.finding(result);
			match inactive_reason(result) {
				Some(reason) => report.describe_inactive(finding, reason),
				None => report.describe(finding),
			}
		}
		for invocation in &self.run.invocations {
			read_invocation(invocation, report);
			let has_no_result = self.run.results.iter().all(Vec::is_empty);
			if has_no_result && invocation.execution_successful == Some(false) {
				report.refuse(INCOMPLETE);
			}
		}
	}

	fn rule(&self, result: &SarifResult) -> Option<&'run Rule> {
		let rule_list = &self.run.tool.driver.rules;
		result
			.rule_index
			.and_then(|index| usize::try_from(index).ok())
			.and_then(|index| rule_list.get(index))
			.or_else(|| {
				let id = result.rule_id.as_ref()?;
				rule_list.iter().find(|rule| rule.id == *id)
			})
	}

	fn suggestion(&self, fix: &Fix, finding: &Finding) -> String {
		let replacement_list: Vec<_> = fix
			.artifact_changes
			.iter()
			.flat_map(|change| {
				let path = change
					.artifact_location
					.as_ref()
					.and_then(|artifact| sarif_location::file(self.run, artifact).uri.as_deref())
					.filter(|uri| !is_same_file(uri, finding.path.as_deref()));
				change
					.replacements
					.iter()
					.map(move |replacement| Replacement {
						end: Region::end(&replacement.deleted_region),
						path,
						start: Region::start(&replacement.deleted_region),
						text: replacement
							.inserted_content
							.as_ref()
							.and_then(|content| content.text.as_deref())
							.unwrap_or_default(),
					})
			})
			.collect();
		let action = fix
			.description
			.as_ref()
			.and_then(|description| description.content())
			.unwrap_or_default();
		replacement::describe(action, &replacement_list, finding)
	}
}

pub(crate) fn incomplete_reason(document: &Sarif) -> Option<&str> {
	document.runs.iter().find_map(|run| {
		run.invocations
			.iter()
			.find_map(stop_reason)
			.or_else(|| run.results.is_none().then_some(INCOMPLETE))
	})
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	json::parse(output, |report, document: Sarif| {
		read(&document, Address::Uri, report);
	})
}

pub(crate) fn read(document: &Sarif, address: Address, report: &mut Report) {
	for run in &document.runs {
		Reader { address, run }.read(report);
	}
}

pub(crate) fn severity_iter(document: &Sarif) -> impl Iterator<Item = Severity> {
	document.runs.iter().flat_map(|run| {
		let reader = Reader {
			address: Address::Uri,
			run,
		};
		run.results
			.iter()
			.flatten()
			.filter(|result| inactive_reason(result).is_none())
			.map(move |result| severity(result, reader.rule(result)))
	})
}

fn filled(template: &str, argument_list: &[String]) -> String {
	argument_list
		.iter()
		.enumerate()
		.fold(template.to_owned(), |text, (index, argument)| {
			text.replace(&format!("{{{index}}}"), argument)
		})
}

fn inactive_reason(result: &SarifResult) -> Option<&str> {
	let kind = result.kind.as_deref().filter(|kind| *kind != "fail");
	let is_suppressed = result.suppressions.iter().flatten().any(|suppression| {
		suppression
			.status
			.as_deref()
			.is_none_or(|status| status == "accepted")
	});
	kind.or_else(|| is_suppressed.then_some("suppressed"))
}

fn message(message: &Message, rule: Option<&Rule>) -> String {
	let template = message.content().or_else(|| {
		let known = rule?;
		message
			.id
			.as_ref()
			.and_then(|id| known.message_strings.get(id))
			.or(known.short_description.as_ref())?
			.content()
	});
	template.map_or_else(String::new, |text| filled(text, &message.arguments))
}

fn notification_iter(invocation: &Invocation) -> impl Iterator<Item = &Notification> {
	invocation
		.tool_configuration_notifications
		.iter()
		.chain(&invocation.tool_execution_notifications)
}

fn read_invocation(invocation: &Invocation, report: &mut Report) {
	for notification in notification_iter(invocation) {
		let content = notification.message.content();
		if notification.level.as_deref() == Some("error") {
			report.refuse(content.unwrap_or(INCOMPLETE));
		}
		if let Some(text) = content {
			report.line(text);
		}
	}
}

fn severity(result: &SarifResult, rule: Option<&Rule>) -> Severity {
	result
		.level
		.as_ref()
		.or_else(|| rule?.default_configuration.as_ref()?.level.as_ref())
		.and_then(|level| Severity::from_word(level))
		.unwrap_or(Severity::Warning)
}

fn is_same_file(uri: &str, path: Option<&Path>) -> bool {
	let fixed = file_path(uri).unwrap_or_else(|| byte_text::path(&decoded(uri)));
	path.is_some_and(|known| known.ends_with(&fixed))
}

fn stop_reason(invocation: &Invocation) -> Option<&str> {
	notification_iter(invocation)
		.find(|notification| {
			let level = notification.level.as_deref();
			!level.is_some_and(|word| HARMLESS_LEVEL_LIST.contains(&word))
		})
		.map(|notification| notification.message.content().unwrap_or(INCOMPLETE))
		.or_else(|| (invocation.execution_successful == Some(false)).then_some(INCOMPLETE))
}

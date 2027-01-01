use serde::Deserialize;

use crate::diagnostic_block::{Margin, block_list};
use crate::document::{Piece, piece_list};
use crate::report::Report;
use crate::tool::network_failure::is_network_failure;
use crate::tool::{Output, cargo_block};
use crate::{Finding, Parsed};

const NO_VERSION: &str = "---";
const REMOVED: &str = "Removed";

#[derive(Debug, Deserialize)]
struct Dependency {
	compat: String,
	latest: String,
	name: String,
	project: String,
}

#[derive(Debug, Deserialize)]
struct Package {
	crate_name: String,
	dependencies: Vec<Dependency>,
}

#[derive(Debug)]
struct Update {
	compatible: Option<String>,
	message: String,
	package_list: Vec<String>,
}

impl Dependency {
	fn message(&self) -> Option<String> {
		let newest = version(&self.latest).or_else(|| version(&self.compat))?;
		let name = &self.name;
		let project = &self.project;
		Some(format!("{name} {project} -> {newest}"))
	}
}

impl Update {
	fn finding(&self) -> Finding {
		let package = self.package_list.join(", ");
		let used = format!("used by {package}");
		let detail = self.compatible.as_ref().map_or_else(
			|| used.clone(),
			|compatible| format!("newest compatible: {compatible}\n{used}"),
		);
		Finding::error(&self.message).detailed(detail)
	}
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	let mut update_list = Vec::new();
	for piece in piece_list(output.stdout) {
		match piece {
			Piece::Document(package) => read_package(&package, &mut update_list, &mut report),
			Piece::Line(line) => report.report_line(line),
			Piece::Unread => report.refuse_unread(),
		}
	}
	for update in &update_list {
		report.describe(update.finding());
	}
	for block in block_list(output.stderr, Margin::None) {
		let found = cargo_block::finding(&block);
		if is_network_failure(&found) {
			report.refuse(&found.message);
		} else {
			report.add(found);
		}
	}
	report.text(output.stderr);
	report.finish()
}

fn read_package(package: &Package, update_list: &mut Vec<Update>, report: &mut Report) {
	for dependency in &package.dependencies {
		let Some(message) = dependency.message() else {
			let name = &dependency.name;
			let project = &dependency.project;
			let latest = &dependency.latest;
			report.line(&format!("{name} {project}: {latest}"));
			continue;
		};
		let owner = package.crate_name.clone();
		if let Some(known) = update_list
			.iter_mut()
			.find(|update| update.message == message)
		{
			known.package_list.push(owner);
		} else {
			update_list.push(Update {
				compatible: version(&dependency.compat)
					.filter(|compatible| *compatible != dependency.latest)
					.map(ToOwned::to_owned),
				message,
				package_list: vec![owner],
			});
		}
	}
}

fn version(text: &str) -> Option<&str> {
	(text != NO_VERSION && text != REMOVED).then_some(text)
}

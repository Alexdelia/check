use crate::report::Report;
use crate::tool::Output;
use crate::tool::tap_line::{TapLine, TapResult};
use crate::tool::tap_place::placed;
use crate::{Finding, Parsed, Severity};

const NO_TEST: &str = "no test";
const REMARK: &[char] = &['#', ' ', '\t'];

#[derive(Debug, Default)]
pub(crate) struct TapReport {
	pub bail: Option<String>,
	pub plan_end: usize,
	pub plan_list: Vec<usize>,
	pub skipped: Option<String>,
	pub test_list: Vec<TapTest>,
}

#[derive(Debug)]
pub(crate) struct TapTest {
	pub name: String,
	pub number: usize,
	pub result: TapResult,
	pub text: String,
}

impl TapReport {
	fn add(&mut self, line: &str) {
		match TapLine::read(line) {
			Some(TapLine::Bail(reason)) if self.bail.is_none() => {
				self.bail = Some(reason.to_owned());
			}
			Some(TapLine::Plan { count, skipped }) => self.add_plan(count, skipped),
			Some(TapLine::Test {
				name,
				number,
				result,
			}) => self.test_list.push(TapTest {
				name: name.to_owned(),
				number: number.unwrap_or_else(|| self.test_list.len().saturating_add(1)),
				result,
				text: String::new(),
			}),
			Some(TapLine::Bail(_)) | None => self.add_text(line),
		}
	}

	fn add_plan(&mut self, count: usize, skipped: Option<&str>) {
		self.plan_end = self.test_list.len();
		self.plan_list.push(count);
		self.skipped = self
			.skipped
			.take()
			.or_else(|| skipped.map(ToOwned::to_owned));
	}

	fn add_text(&mut self, line: &str) {
		let bare = line.trim_start_matches(REMARK);
		if let Some(test) = self
			.test_list
			.last_mut()
			.filter(|test| test.result == TapResult::Failed && !bare.is_empty())
		{
			test.text.push_str(bare);
			test.text.push('\n');
		}
	}

	fn failure_iter(&self) -> impl Iterator<Item = Finding> {
		self.test_list
			.iter()
			.filter(|test| test.result == TapResult::Failed)
			.map(|test| {
				let message = if test.name.is_empty() {
					format!("test {number} failed", number = test.number)
				} else {
					test.name.clone()
				};
				placed(Finding::error(message), &test.text).detailed(test.text.clone())
			})
	}

	fn gap(&self) -> Option<String> {
		if let Some(reason) = &self.bail {
			return Some(match reason.as_str() {
				"" => "bailed out".to_owned(),
				text => format!("bailed out: {text}"),
			});
		}
		let told = self.test_list.len();
		match self.plan_list.as_slice() {
			[] if told == 0 => Some(NO_TEST.to_owned()),
			[] => Some(format!(
				"told {told} {noun} and no plan (1..{told}): it may have ended early",
				noun = noun(told)
			)),
			[0] if told == 0 => self.skipped.is_none().then(|| NO_TEST.to_owned()),
			[plan] if *plan != told => {
				Some(format!("told {told} of {plan} {noun}", noun = noun(*plan)))
			}
			[plan] if (1..told).contains(&self.plan_end) => {
				Some(format!("the plan 1..{plan} stands between the tests"))
			}
			[plan] => self.misnumbered(*plan),
			plan_list => Some(format!(
				"told {count} plans, a run has 1",
				count = plan_list.len()
			)),
		}
	}

	const fn is_empty(&self) -> bool {
		self.bail.is_none() && self.plan_list.is_empty() && self.test_list.is_empty()
	}

	fn misnumbered(&self, plan: usize) -> Option<String> {
		let mut number_list: Vec<usize> = self.test_list.iter().map(|test| test.number).collect();
		number_list.sort_unstable();
		let missing = (1..=plan)
			.zip(number_list)
			.find(|(wanted, number)| wanted != number)?
			.0;
		Some(format!(
			"told {plan} {noun}, but not test {missing}",
			noun = noun(plan)
		))
	}

	pub(crate) fn read(text: &str) -> Self {
		let mut report = Self::default();
		for line in text.lines() {
			report.add(line);
		}
		report
	}
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	let tap = TapReport::read(output.stdout);
	let told = TapReport::read(output.stderr);
	let source = if tap.is_empty() && told.failure_iter().next().is_some() {
		told
	} else {
		tap
	};
	for finding in source.failure_iter() {
		report.add(finding);
	}
	let gap = source.gap();
	let skipped = source.skipped.filter(|_| gap.is_none());
	if let Some(message) = gap {
		report_gap(&mut report, message, output);
	}
	Parsed {
		skipped,
		..report.finish()
	}
}

const fn noun(count: usize) -> &'static str {
	if count == 1 { "test" } else { "tests" }
}

fn report_gap(report: &mut Report, message: String, output: Output<'_>) {
	let words = if message == NO_TEST {
		[output.stderr, output.stdout].join("\n")
	} else {
		String::new()
	};
	report.add(Finding::error(message).detailed(words));
}

pub(crate) fn severity_list(text: &str) -> Vec<Severity> {
	let tap = TapReport::read(text);
	if tap.plan_list.len() == 1 {
		tap.failure_iter().map(|finding| finding.severity).collect()
	} else {
		Vec::new()
	}
}

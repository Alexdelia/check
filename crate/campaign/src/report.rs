use std::path::Path;

use crate::difference_kind::DifferenceKind;
use crate::record::{StepRecord, WalkFolder, WalkHead};
use crate::report_line::{hit_line, log_only_line, name_line, stored_line, turn_line};
use crate::smallest::Smallest;
use crate::start_total::start_table;
use crate::statistic::{mean, median, percentile};
use crate::step::{Disturbance, Question};
use crate::step_text::{difference_text, disturbance_text};
use crate::trouble::{Attempt, OnDisk as _};
use crate::truth::PlainEnd;
use crate::walk_run::is_right;

const COLUMN_LIST: [&str; 15] = [
	"project",
	"steps",
	"wrong passes",
	"tests not named",
	"false KO",
	"damage",
	"no answer",
	"no room",
	"other",
	"not judged",
	"tests in all",
	"tests run, median",
	"tests run, mean",
	"check ms, median / 90 %",
	"plain ms, median / 90 %",
];
const COUNTED_LIST: [DifferenceKind; 6] = [
	DifferenceKind::WrongPass,
	DifferenceKind::MissedTest,
	DifferenceKind::FalseFail,
	DifferenceKind::Damage,
	DifferenceKind::NoAnswer,
	DifferenceKind::NoRoom,
];
const SLOW_PERCENT: usize = 90;

pub(crate) struct Walked {
	pub folder: WalkFolder,
	pub head: WalkHead,
	pub record_list: Vec<StepRecord>,
}

struct TestTotal {
	all: Vec<u64>,
	run: Vec<u64>,
	unknown: usize,
}

impl Walked {
	fn asked_list(&self) -> impl Iterator<Item = &StepRecord> {
		self.record_list.iter().filter(|record| {
			record.step.number > 0
				&& record.step.question == Question::Full
				&& record.answer.trouble.is_none()
				&& record.step.disturbance == Disturbance::Nothing
				&& !record.is_from_nothing
		})
	}

	fn count<F>(&self, is_counted: F) -> usize
	where
		F: Fn(DifferenceKind) -> bool,
	{
		self.record_list
			.iter()
			.filter(|record| {
				record
					.difference
					.iter()
					.any(|difference| is_counted(difference.kind))
			})
			.count()
	}

	fn difference_text(&self) -> String {
		self.record_list
			.iter()
			.filter(|record| !record.difference.is_empty())
			.map(|record| {
				let step = &record.step;
				let head = record
					.difference
					.iter()
					.map(|difference| format!("  {text}\n", text = difference_text(difference)))
					.collect::<Vec<_>>()
					.concat();
				let shown = if is_right(record) {
					String::new()
				} else {
					Smallest::read(&self.folder, step.number).map_or_else(
						|| {
							format!(
								"  campaign repeat {folder} {number}\n",
								folder = self.folder.root.display(),
								number = step.number
							)
						},
						|smallest| {
							format!(
								"  {text}",
								text = smallest.text().replace('\n', "\n  ").trim_end_matches(' ')
							)
						},
					)
				};
				format!(
					"step {number} {kind}: {what} | {question}{disturbance}\n{head}{shown}",
					disturbance = disturbance_text(record),
					kind = step.kind.text(),
					number = step.number,
					question = step.question.text(),
					what = step.what
				)
			})
			.collect::<Vec<_>>()
			.concat()
	}

	fn is_answered(&self, name: &str) -> bool {
		self.record_list
			.iter()
			.flat_map(|record| &record.answer.check)
			.any(|check| check.name == name)
	}

	pub(crate) fn read(path: &Path) -> Attempt<Self> {
		let folder = WalkFolder {
			root: path.canonicalize().at("read", path)?,
		};
		Ok(Self {
			head: folder.known_head()?,
			record_list: folder.step_list()?,
			folder,
		})
	}

	fn row(&self) -> Vec<String> {
		let counted = |kind| self.count(|found| found == kind).to_string();
		let other = self.count(|kind| kind.is_about_check() && !COUNTED_LIST.contains(&kind));
		let not_judged = self.count(|kind| !kind.is_about_check());
		let test_total = self.test_total();
		let check_ms: Vec<u64> = self
			.asked_list()
			.map(|record| record.answer.wall_ms)
			.collect();
		let plain_ms: Vec<u64> = self
			.asked_list()
			.map(|record| record.truth.values().map(|end| end.wall_ms).sum())
			.collect();
		let steps = self
			.record_list
			.iter()
			.filter(|record| record.step.number > 0)
			.count();
		[self.head.plan_name.clone(), steps.to_string()]
			.into_iter()
			.chain(COUNTED_LIST.map(counted))
			.chain([
				other.to_string(),
				not_judged.to_string(),
				number_text(median(&test_total.all)),
				number_text(median(&test_total.run)),
				number_text(mean(&test_total.run)),
				pair_text(&check_ms),
				pair_text(&plain_ms),
			])
			.collect()
	}

	fn test_total(&self) -> TestTotal {
		let mut total = TestTotal {
			all: Vec::new(),
			run: Vec::new(),
			unknown: 0,
		};
		for record in self.asked_list() {
			let counted: Vec<(&String, &PlainEnd)> = record
				.truth
				.iter()
				.filter(|(_, end)| end.test_count.is_some_and(|count| count > 0))
				.collect();
			if counted.is_empty() {
				continue;
			}
			let run_list: Option<Vec<u64>> = counted
				.iter()
				.map(|(name, _)| {
					record
						.answer
						.check
						.iter()
						.find(|check| check.name == **name)
						.and_then(|check| check.test_run)
				})
				.collect();
			if let Some(known) = run_list {
				total
					.all
					.push(counted.iter().filter_map(|(_, end)| end.test_count).sum());
				total.run.push(known.into_iter().sum());
			} else {
				total.unknown = total.unknown.saturating_add(1);
			}
		}
		total
	}

	pub(crate) fn text(&self) -> String {
		let without_truth = name_line(
			"no plain command for",
			self.record_list
				.iter()
				.flat_map(|record| &record.without_truth),
		);
		let without_check = name_line(
			"not in any answer of `check`",
			self.record_list
				.iter()
				.flat_map(|record| record.truth.keys())
				.filter(|name| !self.is_answered(name)),
		);
		let unknown = self.test_total().unknown;
		let unknown_text = if unknown == 0 {
			String::new()
		} else {
			format!("tests run is not known in {unknown} steps, they are in no number\n")
		};
		let measured = format!(
			"times and tests: {count} steps, asked once with `check --full`, none from nothing\n",
			count = self.asked_list().count()
		);
		let fact = [
			measured,
			unknown_text,
			turn_line(&self.record_list),
			stored_line(&self.record_list),
			hit_line(&self.record_list),
			log_only_line(&self.record_list),
			without_truth,
			without_check,
		]
		.concat();
		format!(
			"{table}\n{fact}\n{starts}\n{difference}",
			difference = self.difference_text(),
			starts = start_table(&self.record_list),
			table = table(&[self.row()])
		)
	}
}

fn number_text(number: Option<u64>) -> String {
	number.map_or_else(|| "-".to_owned(), |known| known.to_string())
}

fn pair_text(number_list: &[u64]) -> String {
	format!(
		"{middle} / {slow}",
		middle = number_text(median(number_list)),
		slow = number_text(percentile(number_list, SLOW_PERCENT))
	)
}

fn table(row_list: &[Vec<String>]) -> String {
	let head = format!("| {name} |\n", name = COLUMN_LIST.join(" | "));
	let line = format!("|{dash}\n", dash = "---|".repeat(COLUMN_LIST.len()));
	let body = row_list
		.iter()
		.map(|row| format!("| {cell} |\n", cell = row.join(" | ")))
		.collect::<Vec<_>>()
		.concat();
	[head, line, body].concat()
}

pub(crate) fn whole_text(walked_list: &[Walked]) -> String {
	match walked_list {
		[only] => only.text(),
		several => {
			let row_list: Vec<Vec<String>> = several.iter().map(Walked::row).collect();
			let detail = several
				.iter()
				.map(|walked| {
					format!(
						"\n{name}\n\n{text}",
						name = walked.head.plan_name,
						text = walked.text()
					)
				})
				.collect::<Vec<_>>()
				.concat();
			[table(&row_list), detail].concat()
		}
	}
}

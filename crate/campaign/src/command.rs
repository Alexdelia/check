use std::path::PathBuf;

use clap::{Parser, Subcommand};

const DEFAULT_FROM_NOTHING: u64 = 25;
const DEFAULT_STEP: u64 = 60;
const DEFAULT_TRY: usize = 24;

#[derive(Debug, Parser)]
#[command(
	name = "campaign",
	about = "walk through a real project with thousands of edits and compare `check` with the plain tools",
	version
)]
pub(crate) struct Cli {
	#[command(subcommand)]
	pub command: CampaignCommand,
}

#[derive(Debug, Subcommand)]
pub(crate) enum CampaignCommand {
	#[command(about = "find the smallest set of steps that shows the difference of a step again")]
	Repeat {
		#[arg(long, help = "another `check` to ask, a program or its nix store path")]
		check: Option<PathBuf>,
		#[arg(help = "work folder of the walk")]
		folder: PathBuf,
		#[arg(help = "number of the step")]
		step: u64,
		#[arg(long, default_value_t = DEFAULT_TRY, help = "most tries")]
		limit: usize,
	},
	#[command(about = "tell what was found, 1 table over all walks and every difference")]
	Report {
		#[arg(required = true, help = "work folders")]
		folder: Vec<PathBuf>,
	},
	#[command(
		about = "walk: edit, ask `check`, ask the plain tools, compare",
		after_help = "a plan whose `image` is not `none` runs code of somebody else: only in a sandbox of that image, where CAMPAIGN_SANDBOX=<image> is set

exit: 0 no difference, 1 a difference, 64 usage, 71 a program failed, 74 disk, 78 plan"
	)]
	Run {
		#[arg(help = "plan of the project, `plan/<name>.toml`")]
		plan: PathBuf,
		#[arg(long, help = "the `check` to judge, a program or its nix store path")]
		check: PathBuf,
		#[arg(long, help = "work folder, new for each walk")]
		folder: PathBuf,
		#[arg(
			long,
			default_value_t = DEFAULT_FROM_NOTHING,
			help = "every n-th step asks the plain commands in a new clone, 0 for never"
		)]
		from_nothing: u64,
		#[arg(long, help = "go on with a walk that was cut")]
		resume: bool,
		#[arg(long, default_value_t = 1, help = "same seed, same walk")]
		seed: u64,
		#[arg(long, default_value_t = DEFAULT_STEP, help = "number of the last step")]
		step: u64,
	},
}

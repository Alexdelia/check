use std::env::vars_os;
use std::ffi::OsString;
use std::io;
use std::process::ExitCode;

use app::{AppId, Environment};
use capture::System;
use clap::Parser as _;
use clap::error::ErrorKind;
use clock::SystemClock;
use ui::Stdio;

use crate::command::{CampaignCommand, Cli};
use crate::place::EnvironmentMap;
use crate::repeat::RepeatOrder;
use crate::report::{Walked, whole_text};
use crate::trouble::{Attempt, Trouble};
use crate::walk_run::{WalkOrder, World};

const APP: AppId = AppId {
	about: "walk through a real project and compare `check` with the plain tools",
	env_prefix: "CAMPAIGN",
	name: "campaign",
	scope: None,
	version: env!("CARGO_PKG_VERSION"),
};
const DIFFERENT: u8 = 1;
const UNWRITTEN: u8 = 74;
const USAGE: u8 = 64;

fn done(command: CampaignCommand, stdio: &mut Stdio) -> Attempt<bool> {
	let environment: EnvironmentMap = vars_os().collect();
	let mut told = |text: &str| out(stdio, text);
	let mut world = World {
		capture: &System,
		clock: &SystemClock::start(),
		environment: &environment,
		told: &mut told,
	};
	match command {
		CampaignCommand::Repeat {
			check,
			folder,
			step,
			limit,
		} => RepeatOrder {
			check,
			folder,
			limit,
			step,
		}
		.run(&mut world),
		CampaignCommand::Report { folder } => {
			let walked_list = folder
				.iter()
				.map(|path| Walked::read(path))
				.collect::<Attempt<Vec<_>>>()?;
			(world.told)(&whole_text(&walked_list)).map(|()| true)
		}
		CampaignCommand::Run {
			plan,
			check,
			folder,
			from_nothing,
			resume,
			seed,
			step,
		} => WalkOrder {
			check,
			folder,
			from_nothing,
			is_resumed: resume,
			plan,
			seed,
			step,
		}
		.run(&mut world),
	}
}

pub fn main_entry<L>(argument_list: L) -> ExitCode
where
	L: IntoIterator<Item = OsString>,
{
	let mut stdio = Stdio::process(&Environment::from_process(APP).ui);
	let command = match Cli::try_parse_from(argument_list) {
		Ok(cli) => cli.command,
		Err(error) => return ExitCode::from(refused(&error, &mut stdio)),
	};
	ExitCode::from(match done(command, &mut stdio) {
		Ok(true) => 0,
		Ok(false) => DIFFERENT,
		Err(trouble) => {
			let written = stdio.machine().err(&format!("error: {trouble}\n"));
			written.map_or(UNWRITTEN, |()| trouble.exit())
		}
	})
}

fn out(stdio: &mut Stdio, text: &str) -> Attempt<()> {
	stdio
		.machine()
		.out(text)
		.map_err(|error: io::Error| Trouble::Disk(format!("cannot print: {error}")))
}

fn refused(error: &clap::Error, stdio: &mut Stdio) -> u8 {
	let text = error.render().to_string();
	let is_asked = matches!(
		error.kind(),
		ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
	);
	let written = if is_asked {
		stdio.machine().out(&text)
	} else {
		stdio.machine().err(&text)
	};
	written.map_or(UNWRITTEN, |()| if is_asked { 0 } else { USAGE })
}

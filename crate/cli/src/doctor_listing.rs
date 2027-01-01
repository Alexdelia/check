use cli_core::doctor::Status;
use ui::prose;
use ui::resource::{hinted_command, value};
use workspace::ListingSource;

use crate::failure::Failure;
use crate::process_host::ProcessHost;

const SHOWN_COUNT: usize = 3;

pub(crate) fn listing_status(host: &ProcessHost) -> Option<Status> {
	let place = host.place(&host.setting_request(None)).ok()?;
	let git = place.git.as_ref()?;
	let repository = host.cache().ok()?.repository(place.common_dir());
	let source = ListingSource::new(&repository, &place.root, &host.caller);
	let wrong = match source.wrong_path_set(git) {
		Ok(wrong) => wrong,
		Err(error) => {
			return Some(Status::Warned {
				help: prose!("{}", hinted_command(&["git", "status"])),
				prose: Failure::from(error).notice().prose,
			});
		}
	};
	if wrong.is_empty() {
		return Some(Status::Ok);
	}
	source.forget();
	let shown_list: Vec<String> = wrong
		.iter()
		.take(SHOWN_COUNT)
		.map(|path| path.display().to_string())
		.collect();
	let rest = match wrong.len().saturating_sub(SHOWN_COUNT) {
		0 => String::new(),
		count => format!(" and {count} more"),
	};
	let names = format!("{shown}{rest}", shown = shown_list.join(", "));
	Some(Status::Missing {
		help: prose!(
			"the listing is made again, judge once more with {}",
			hinted_command(&["check", "--full"])
		),
		prose: prose!("not as git lists it: {}", value(&names)),
	})
}

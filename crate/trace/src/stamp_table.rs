use std::collections::BTreeMap;
use std::fs::{self, File, Metadata};
use std::io::{self, Write as _};
use std::os::fd::AsFd as _;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use capture::parallel_map;
use once::ContentHash;
use tempfile::NamedTempFile;
use tree::Stamp;

use crate::file_system::{FileSystem, FileSystemLook, file_system_at};
use crate::known_content::KnownContent;
use crate::learned_content::{KnownMap, LearnedContent};
use crate::listing::listing_hash;
use crate::stamp_form::{read_form, written_form};
use crate::survey::is_missing;
use crate::witness::{Witness, is_folder};
use crate::write_back::{SETTING_FOLDER, SHORTEST_DISTANCE, written_back_after};
use crate::{Access, UsedPath};

const KEPT_DAY_COUNT: u32 = 30;
const SECOND_PER_DAY: u64 = 86_400;

#[derive(Debug)]
pub struct StampTable {
	day: u32,
	file: Option<PathBuf>,
	file_system: FileSystemLook,
	known_map: KnownMap,
	learned: LearnedContent,
	now: SystemTime,
	seen_map: BTreeMap<Vec<u8>, Stamp>,
	written_back_after: Duration,
}

impl Default for StampTable {
	fn default() -> Self {
		Self {
			day: 0,
			file: None,
			file_system: FileSystem::of,
			known_map: KnownMap::new(),
			learned: LearnedContent::default(),
			now: UNIX_EPOCH,
			seen_map: BTreeMap::new(),
			written_back_after: SHORTEST_DISTANCE,
		}
	}
}

impl StampTable {
	pub fn content(&self, path: &Path, metadata: &Metadata) -> io::Result<String> {
		let stamp = Stamp::of(metadata);
		let name = path.as_os_str().as_bytes();
		if let Some(known) = self.remembered(name, &stamp) {
			return Ok(known.text());
		}
		let file = File::open(path)?;
		let content = ContentHash::of_reader(&file)?.to_string();
		if self.is_trusted(&stamp, &file)
			&& let Some(known) = KnownContent::new(&content, self.day, stamp)
		{
			self.learned.add(name, known);
		}
		Ok(content)
	}

	pub(crate) fn holds_its_content(&self, path: &Path, first_seen: Option<&Stamp>) -> bool {
		let (Some(known), Some(first)) = (self.known(path), first_seen) else {
			return false;
		};
		known.stamp == *first
			&& fs::metadata(path).is_ok_and(|metadata| {
				metadata.is_file()
					&& Stamp::of(&metadata).mode() == known.stamp.mode()
					&& self
						.content(path, &metadata)
						.is_ok_and(|content| content == known.text())
			})
	}

	fn is_hard_linked_only(&self, used: &UsedPath, now: &Metadata) -> bool {
		let (Some(known), Some(first)) = (self.known(&used.path), &used.first_seen) else {
			return false;
		};
		now.is_file()
			&& known.stamp.is_same_but_for_change_time(first)
			&& known.stamp.is_same_but_for_change_time(&Stamp::of(now))
			&& self
				.content(&used.path, now)
				.is_ok_and(|content| content == known.text())
	}

	fn is_moved(&self, used: &UsedPath) -> bool {
		let own = match fs::symlink_metadata(&used.path) {
			Ok(own) => own,
			Err(error) => {
				return used.access != Access::Absent
					|| used.first_seen.is_some()
					|| !is_missing(&error);
			}
		};
		let followed = if own.is_symlink() {
			fs::metadata(&used.path)
		} else {
			Ok(own.clone())
		};
		let own_stamp = Stamp::of(&own);
		if used.access == Access::Absent {
			let leads_to_nothing = followed.is_err_and(|error| is_missing(&error));
			return !leads_to_nothing || used.first_seen != Some(own_stamp);
		}
		let witness = self.witness(used);
		if witness.is_turned(&own_stamp) {
			return true;
		}
		let Ok(now) = followed else {
			return used.first_seen != Some(own_stamp);
		};
		!witness.has_seen(&Stamp::of(&now))
			&& !is_still_a_folder(used, &now, own.is_symlink())
			&& !is_listed_as_before(used)
			&& !self.is_hard_linked_only(used, &now)
	}

	fn is_trusted(&self, stamp: &Stamp, file: &File) -> bool {
		(self.file_system)(file.as_fd()).has_written_back(stamp, self.now, self.written_back_after)
			&& file
				.metadata()
				.is_ok_and(|metadata| Stamp::of(&metadata) == *stamp)
	}

	pub fn keep(&self) -> io::Result<()> {
		let Some(file) = &self.file else {
			return Ok(());
		};
		let Some(learned_map) = self.learned.take_unwritten() else {
			return Ok(());
		};
		self.write(file, &learned_map)
			.inspect_err(|_| self.learned.set_unwritten())
	}

	pub fn know<Seen>(&mut self, seen: Seen)
	where
		Seen: IntoIterator<Item = (PathBuf, Stamp)>,
	{
		let mut file_system_map: BTreeMap<u64, FileSystem> = BTreeMap::new();
		for (path, stamp) in seen {
			let device = stamp.device();
			let known = file_system_map
				.get(&device)
				.copied()
				.or_else(|| file_system_at(&path, device, self.file_system));
			let Some(file_system) = known else {
				continue;
			};
			let _: Option<FileSystem> = file_system_map.insert(device, file_system);
			if file_system.tells_each_change(&stamp, self.now) {
				let name = path.into_os_string().into_encoded_bytes();
				let _: &mut Stamp = self.seen_map.entry(name).or_insert(stamp);
			}
		}
	}

	fn known(&self, path: &Path) -> Option<&KnownContent> {
		self.known_map.get(path.as_os_str().as_bytes())
	}

	#[must_use]
	pub fn moved_list(&self, used_list: &[UsedPath], thread_count: usize) -> Vec<PathBuf> {
		parallel_map(thread_count, used_list, |used| {
			self.is_moved(used).then(|| used.path.clone())
		})
		.into_iter()
		.flatten()
		.collect()
	}

	#[must_use]
	pub fn open(file: PathBuf, now: SystemTime) -> Self {
		Self {
			written_back_after: written_back_after(Path::new(SETTING_FOLDER)),
			..Self::open_with(file, now, FileSystem::of)
		}
	}

	pub(crate) fn open_with(file: PathBuf, now: SystemTime, file_system: FileSystemLook) -> Self {
		let known_map = fs::read(&file)
			.ok()
			.and_then(|byte_list| read_form(&byte_list))
			.unwrap_or_default();
		Self {
			day: day_of(now),
			file: Some(file),
			file_system,
			known_map,
			learned: LearnedContent::default(),
			now,
			seen_map: BTreeMap::new(),
			written_back_after: SHORTEST_DISTANCE,
		}
	}

	fn remembered(&self, name: &[u8], stamp: &Stamp) -> Option<KnownContent> {
		let Some(known) = self
			.known_map
			.get(name)
			.filter(|known| known.stamp == *stamp)
		else {
			return self.learned.get(name).filter(|known| known.stamp == *stamp);
		};
		if known.day != self.day {
			let used_today = KnownContent {
				day: self.day,
				..*known
			};
			self.learned.add(name, used_today);
		}
		Some(*known)
	}

	fn witness<'seen>(&'seen self, used: &'seen UsedPath) -> Witness<'seen> {
		Witness {
			first: used.first_seen.as_ref(),
			known: self.known(&used.path).map(|known| &known.stamp),
			own: used.first_own.as_ref(),
			told: self.seen_map.get(used.path.as_os_str().as_bytes()),
		}
	}

	fn write(&self, file: &Path, learned_map: &KnownMap) -> io::Result<()> {
		let mut kept_map: BTreeMap<&[u8], &KnownContent> = self
			.known_map
			.iter()
			.filter(|(_, known)| known.day.saturating_add(KEPT_DAY_COUNT) >= self.day)
			.map(|(name, known)| (name.as_slice(), known))
			.collect();
		kept_map.extend(
			learned_map
				.iter()
				.map(|(name, known)| (name.as_slice(), known)),
		);
		let form = written_form(&kept_map);
		let folder = file.parent().unwrap_or_else(|| Path::new("."));
		fs::create_dir_all(folder)?;
		let mut draft = NamedTempFile::new_in(folder)?;
		draft.write_all(&form)?;
		drop(draft.persist(file).map_err(|refused| refused.error)?);
		Ok(())
	}
}

fn day_of(now: SystemTime) -> u32 {
	now.duration_since(UNIX_EPOCH)
		.ok()
		.and_then(|age| u32::try_from(age.as_secs().div_euclid(SECOND_PER_DAY)).ok())
		.unwrap_or_default()
}

fn is_listed_as_before(used: &UsedPath) -> bool {
	used.access == Access::List
		&& used
			.first_listing
			.is_some_and(|before| listing_hash(&used.path).is_ok_and(|now| now == before))
}

fn is_still_a_folder(used: &UsedPath, now: &Metadata, is_link: bool) -> bool {
	used.access != Access::List
		&& now.is_dir()
		&& used.first_seen.is_some_and(|first| {
			is_folder(&first) && (!is_link || first.is_of_the_same_inode(&Stamp::of(now)))
		})
}

use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unreadable {
	Broken,
	LinkTimeCode,
	NotElf,
	OtherMachine,
	ThinArchive,
	UnknownRelocation(u32),
}

impl Error for Unreadable {}

impl fmt::Display for Unreadable {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Broken => f.write_str("the file is damaged"),
			Self::LinkTimeCode => {
				f.write_str("it holds no machine code, only code the linker compiles")
			}
			Self::NotElf => f.write_str("it is no ELF file"),
			Self::OtherMachine => f.write_str("it is not made for x86_64"),
			Self::ThinArchive => f.write_str("it is an archive that only names its files"),
			Self::UnknownRelocation(kind) => {
				write!(f, "it uses relocation {kind}, which is not known")
			}
		}
	}
}

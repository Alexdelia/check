use crate::elf::Elf;
use crate::symbol::Symbol;
use crate::symbol_atom::is_of_tool;
use crate::table_builder::TableBuilder;
use crate::{Digest, Unreadable};

pub(crate) fn add_wanted_list(elf: &Elf<'_>, builder: &mut TableBuilder) -> Result<(), Unreadable> {
	for symbol in elf.symbol_list.iter().filter(|symbol| is_wanted(symbol)) {
		let name = builder.add_name(Digest::of(symbol.name), symbol.name)?;
		builder.table.wanted_list.push(name);
	}
	Ok(())
}

fn is_wanted(symbol: &Symbol<'_>) -> bool {
	!symbol.is_defined()
		&& !symbol.is_local()
		&& !symbol.is_weak()
		&& !symbol.name.is_empty()
		&& !is_of_tool(symbol)
}

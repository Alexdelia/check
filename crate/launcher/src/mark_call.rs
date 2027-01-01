use crate::call::Call;
use crate::deed::Deed;

pub(crate) static MARK_LIST: [Call; 1] = [Call::new("write", [1, 64, 4], Deed::WriteError)];

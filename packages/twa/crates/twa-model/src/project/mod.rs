mod embedded;
mod installed;
mod locked;

use std::path::Path;
use twa_php::index::Index;
use twa_php::index::source::Origin;

pub fn open(directory: &Path) -> Result<Index, String> {
    let index = Index::open(directory, embedded::embedded()).map_err(|wrong| wrong.to_string())?;
    let sdk = index.class(embedded::SDK_SIGN).ok().and_then(|sign| index.unit_of(&sign));
    let is_embedded = sdk.is_some_and(|unit| unit.origin == Origin::Library);
    let refused = if is_embedded { locked::refused(directory) } else { installed::refused(&index) };

    refused.map_or(Ok(index), Err)
}

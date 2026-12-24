use mago_database::DatabaseReader;
use mago_database::file::FileId;
use mago_prelude::Prelude;

pub fn extension(prelude: &Prelude, file: &FileId) -> String {
    let file = prelude.database.get_ref(file).unwrap_or_else(|error| panic!("Unable to find a stub of PHP: {error}."));
    let name = String::from_utf8_lossy(&file.name);

    name.trim_start_matches("mago_prelude_extensions/").trim_end_matches(".php").into()
}

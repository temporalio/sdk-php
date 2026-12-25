use super::super::class::{ENVIRONMENT, INPUT, PURE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["phar", "zip"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (PURE, &["phar::createdefaultstub", "phar::isvalidpharfilename", "phardata::createdefaultstub", "phardata::isvalidpharfilename"]),
            (
                ENVIRONMENT,
                &[
                    "phar::apiversion",
                    "phar::cancompress",
                    "phar::canwrite",
                    "phar::getsupportedcompression",
                    "phar::getsupportedsignatures",
                    "phar::running",
                    "phardata::apiversion",
                    "phardata::cancompress",
                    "phardata::canwrite",
                    "phardata::getsupportedcompression",
                    "phardata::getsupportedsignatures",
                    "phardata::running",
                    "ziparchive::iscompressionmethodsupported",
                    "ziparchive::isencryptionmethodsupported",
                ],
            ),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["ZipArchive::LIBZIP_VERSION"])] },
};

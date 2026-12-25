use super::super::class::{Class::Reads, ENVIRONMENT, INPUT, OUTPUT, PURE, SHARED_STATE};
use super::super::group::{Group, Rows};
use twa_ir::effect::Read::{Input, Output};

pub const GROUP: Group = Group {
    extensions: &["brotli", "bz2", "lzf", "snappy", "zlib", "zstd"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (
                INPUT,
                &[
                    "bzerrno", "bzerror", "bzerrstr", "bzopen", "bzread", "gzeof", "gzfile", "gzgetc", "gzgets", "gzopen", "gzread", "gzrewind", "gzseek",
                    "gztell",
                ],
            ),
            (OUTPUT, &["bzclose", "bzflush", "bzwrite", "gzclose", "gzputs", "gzwrite"]),
            (Reads(&[Input, Output]), &["gzpassthru", "readgzfile"]),
            (ENVIRONMENT, &["lzf_optimized_for", "zlib_get_coding_type"]),
            (SHARED_STATE, &["ob_gzhandler"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["ZLIB_VERNUM", "ZLIB_VERSION", "ZSTD_VERSION_*"])] },
};

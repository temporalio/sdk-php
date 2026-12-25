use super::super::class::{Class::Reads, INPUT, OUTPUT, PURE};
use super::super::group::{Group, Rows};
use twa_ir::effect::Read::{Input, Output};

pub const GROUP: Group = Group {
    extensions: &["spl"],
    functions: Rows {
        other: None,
        rows: &[
            (
                PURE,
                &[
                    "filesystemiterator::getflags",
                    "filesystemiterator::setflags",
                    "recursivedirectoryiterator::getsubpath",
                    "recursivedirectoryiterator::getsubpathname",
                    "splfileobject::getchildren",
                    "splfileobject::getcsvcontrol",
                    "splfileobject::getflags",
                    "splfileobject::getmaxlinelen",
                    "splfileobject::haschildren",
                    "splfileobject::setcsvcontrol",
                    "splfileobject::setflags",
                    "splfileobject::setmaxlinelen",
                ],
            ),
            (
                INPUT,
                &[
                    "directoryiterator::*",
                    "filesystemiterator::*",
                    "globiterator::*",
                    "recursivedirectoryiterator::*",
                    "splfileinfo::getatime",
                    "splfileinfo::getctime",
                    "splfileinfo::getgroup",
                    "splfileinfo::getinode",
                    "splfileinfo::getlinktarget",
                    "splfileinfo::getmtime",
                    "splfileinfo::getowner",
                    "splfileinfo::getperms",
                    "splfileinfo::getrealpath",
                    "splfileinfo::getsize",
                    "splfileinfo::gettype",
                    "splfileinfo::isdir",
                    "splfileinfo::isexecutable",
                    "splfileinfo::isfile",
                    "splfileinfo::islink",
                    "splfileinfo::isreadable",
                    "splfileinfo::iswritable",
                    "splfileinfo::openfile",
                    "splfileobject::*",
                ],
            ),
            (OUTPUT, &["splfileobject::fflush", "splfileobject::fputcsv", "splfileobject::ftruncate", "splfileobject::fwrite"]),
            (Reads(&[Input, Output]), &["splfileobject::fpassthru"]),
        ],
    },
    constants: Rows { other: None, rows: &[] },
};

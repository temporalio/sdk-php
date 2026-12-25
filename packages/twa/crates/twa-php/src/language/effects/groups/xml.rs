use super::super::class::{Class::NotKnown, ENVIRONMENT, INPUT, OUTPUT, PURE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["dom", "simple-xml", "xml", "xmlreader", "xmlwriter", "xsl"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (
                INPUT,
                &[
                    "dom\\document::relaxngvalidate",
                    "dom\\document::schemavalidate",
                    "dom\\htmldocument::createfromfile",
                    "dom\\xmldocument::createfromfile",
                    "dom\\xmldocument::validate",
                    "dom\\xmldocument::xinclude",
                    "domdocument::load",
                    "domdocument::loadhtmlfile",
                    "domdocument::relaxngvalidate",
                    "domdocument::schemavalidate",
                    "domdocument::validate",
                    "domdocument::xinclude",
                    "simplexml_load_file",
                    "xmlreader::fromstream",
                    "xmlreader::fromuri",
                    "xmlreader::open",
                    "xmlreader::setrelaxngschema",
                    "xmlreader::setschema",
                ],
            ),
            (
                OUTPUT,
                &[
                    "dom\\htmldocument::savehtmlfile",
                    "dom\\htmldocument::savexmlfile",
                    "dom\\node::c14nfile",
                    "dom\\xmldocument::savexmlfile",
                    "domdocument::save",
                    "domdocument::savehtmlfile",
                    "domnode::c14nfile",
                    "xmlwriter::openuri",
                    "xmlwriter::tostream",
                    "xmlwriter::touri",
                    "xmlwriter_open_uri",
                    "xsltprocessor::setprofiling",
                    "xsltprocessor::transformtouri",
                ],
            ),
            (ENVIRONMENT, &["xsltprocessor::hasexsltsupport"]),
            (
                NotKnown("the schema can include a file"),
                &[
                    "dom\\document::relaxngvalidatesource",
                    "dom\\document::schemavalidatesource",
                    "domdocument::relaxngvalidatesource",
                    "domdocument::schemavalidatesource",
                    "xmlreader::setrelaxngschemasource",
                ],
            ),
            (
                NotKnown("the style sheet can read a file or the clock"),
                &["xsltprocessor::importstylesheet", "xsltprocessor::transformtodoc", "xsltprocessor::transformtoxml"],
            ),
            (
                NotKnown("an expression can call a function of PHP"),
                &[
                    "dom\\xpath::registerphpfunctionns",
                    "dom\\xpath::registerphpfunctions",
                    "domxpath::registerphpfunctionns",
                    "domxpath::registerphpfunctions",
                    "xsltprocessor::registerphpfunctionns",
                    "xsltprocessor::registerphpfunctions",
                ],
            ),
            (NotKnown("the target of the writer decides"), &["xmlwriter::flush", "xmlwriter_flush"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["LIBEXSLT_*", "LIBXSLT_*", "XML_SAX_IMPL"])] },
};

use super::row::{Row, row};
use crate::php::CleanWith::{AbsoluteText, AbsoluteTextOrArgument, Argument, CompleteFormat};

pub const ROWS: &[Row] = &[
    row("time microtime hrtime gettimeofday"),
    row("date gmdate idate strftime gmstrftime").clean_with(Argument(1)),
    row("strtotime").clean_with(AbsoluteTextOrArgument(1)),
    row("getdate localtime unixtojd easter_date easter_days").clean_with(Argument(0)),
    row("mktime gmmktime").clean_with(Argument(5)),
    row("DateTime::__construct DateTimeImmutable::__construct").clean_with(AbsoluteText),
    row("date_create date_create_immutable").clean_with(AbsoluteText),
    row("DateTime::createFromFormat DateTimeImmutable::createFromFormat")
        .clean_with(CompleteFormat),
    row("date_create_from_format date_create_immutable_from_format").clean_with(CompleteFormat),
    row("date_default_timezone_get"),
    row("IntlCalendar::getNow intlcal_get_now"),
    row("IntlCalendar::createInstance intlcal_create_instance"),
    row("IntlGregorianCalendar::createInstance"),
    row("IntlGregorianCalendar::__construct intlgregcal_create_instance").clean_with(Argument(2)),
    row("IntlTimeZone::createDefault intltz_create_default intlz_create_default"),
    row("MongoDB\\BSON\\UTCDateTime::__construct").clean_with(Argument(0)),
    row("openssl_csr_sign openssl_x509_checkpurpose"),
    row("Grpc\\Timeval::now ZMQ::clock"),
];

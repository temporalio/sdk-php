use super::row::{Row, row};

pub const ROWS: &[Row] = &[
    row("time microtime hrtime gettimeofday"),
    row("date gmdate idate strftime gmstrftime").clean_with(1),
    row("strtotime").clean_with(1).clean_with_an_absolute_date(),
    row("getdate localtime unixtojd easter_date easter_days").clean_with(0),
    row("mktime gmmktime").clean_with(5),
    row("DateTime::__construct DateTimeImmutable::__construct").clean_with_an_absolute_date(),
    row("date_create date_create_immutable").clean_with_an_absolute_date(),
    row("date_default_timezone_get"),
    row("IntlCalendar::getNow intlcal_get_now"),
    row("IntlCalendar::createInstance intlcal_create_instance"),
    row("IntlGregorianCalendar::createInstance"),
    row("IntlGregorianCalendar::__construct intlgregcal_create_instance").clean_with(2),
    row("IntlTimeZone::createDefault intltz_create_default intlz_create_default"),
    row("MongoDB\\BSON\\UTCDateTime::__construct").clean_with(0),
    row("openssl_csr_sign openssl_x509_checkpurpose"),
    row("Grpc\\Timeval::now ZMQ::clock"),
];

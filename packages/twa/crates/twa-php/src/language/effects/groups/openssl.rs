use super::super::class::{
    Class::{NotKnown, Reads},
    ENVIRONMENT, INPUT, OUTPUT, PURE, RANDOM, SHARED_STATE,
};
use super::super::group::{Group, Rows};
use twa_ir::effect::Read::{Clock, Input, Output, Random};

pub const GROUP: Group = Group {
    extensions: &["openssl", "openssl_tls"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (
                RANDOM,
                &[
                    "openssl_csr_new",
                    "openssl_pkcs12_export",
                    "openssl_pkey_new",
                    "openssl_public_encrypt",
                    "openssl_random_pseudo_bytes",
                    "openssl_seal",
                    "openssl_sign",
                    "openssl_spki_new",
                ],
            ),
            (Reads(&[Random, Clock]), &["openssl_csr_sign"]),
            (INPUT, &["openssl_cms_read"]),
            (Reads(&[Input, Clock]), &["openssl_x509_checkpurpose"]),
            (Reads(&[Input, Output]), &["openssl_cms_decrypt", "openssl_pkcs7_decrypt"]),
            (Reads(&[Input, Output, Clock]), &["openssl_cms_sign", "openssl_cms_verify", "openssl_pkcs7_sign", "openssl_pkcs7_verify"]),
            (Reads(&[Input, Output, Random]), &["openssl_cms_encrypt", "openssl_pkcs7_encrypt"]),
            (OUTPUT, &["openssl_csr_export_to_file", "openssl_x509_export_to_file"]),
            (Reads(&[Output, Random]), &["openssl_pkcs12_export_to_file", "openssl_pkey_export_to_file"]),
            (ENVIRONMENT, &["openssl_get_cert_locations", "openssl_get_cipher_methods", "openssl_get_curve_names", "openssl_get_md_methods"]),
            (SHARED_STATE, &["openssl_error_string"]),
            (
                NotKnown("the key or the certificate can be the name of a file"),
                &[
                    "openssl_csr_export",
                    "openssl_csr_get_public_key",
                    "openssl_csr_get_subject",
                    "openssl_get_privatekey",
                    "openssl_get_publickey",
                    "openssl_open",
                    "openssl_pkey_derive",
                    "openssl_pkey_get_private",
                    "openssl_pkey_get_public",
                    "openssl_private_decrypt",
                    "openssl_private_encrypt",
                    "openssl_public_decrypt",
                    "openssl_verify",
                    "openssl_x509_check_private_key",
                    "openssl_x509_export",
                    "openssl_x509_fingerprint",
                    "openssl_x509_parse",
                    "openssl_x509_read",
                    "openssl_x509_verify",
                ],
            ),
            (NotKnown("a pass phrase adds random data"), &["openssl_pkey_export"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["OPENSSL_DEFAULT_STREAM_CIPHERS", "OPENSSL_VERSION_*"])] },
};

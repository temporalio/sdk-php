use super::row::{Row, row};
use crate::php::CleanWith::Argument;

pub const ROWS: &[Row] = &[
    row("random_int random_bytes rand mt_rand lcg_value"),
    row("shuffle array_rand str_shuffle"),
    row("password_hash"),
    row("Random\\Randomizer::__construct").clean_with(Argument(0)),
    row("Random\\Engine\\Mt19937::__construct").clean_with(Argument(0)),
    row("Random\\Engine\\PcgOneseq128XslRr64::__construct").clean_with(Argument(0)),
    row("Random\\Engine\\Xoshiro256StarStar::__construct").clean_with(Argument(0)),
    row("Random\\Engine\\Secure::generate"),
    row("gmp_random_bits gmp_random_range"),
    row("openssl_random_pseudo_bytes openssl_pkey_new openssl_csr_new"),
    row("openssl_seal openssl_public_encrypt openssl_pkcs12_export"),
    row("sodium_crypto_*_keygen"),
    row("sodium_crypto_*_keypair").except(
        "sodium_crypto_box_seed_keypair sodium_crypto_kem_seed_keypair \
         sodium_crypto_kem_mlkem768_seed_keypair sodium_crypto_kx_seed_keypair \
         sodium_crypto_sign_seed_keypair",
    ),
    row("sodium_crypto_core_ristretto255_random sodium_crypto_core_ristretto255_scalar_random"),
    row("sodium_crypto_box_seal sodium_crypto_kem_enc sodium_crypto_kem_mlkem768_enc"),
    row("sodium_crypto_ipcrypt_nd_encrypt sodium_crypto_ipcrypt_ndx_encrypt"),
    row("sodium_crypto_pwhash_str sodium_crypto_pwhash_scryptsalsa208sha256_str"),
    row("sodium_crypto_secretstream_xchacha20poly1305_init_push"),
    row("Sodium\\randombytes_*"),
    row("Sodium\\crypto_box_keypair Sodium\\crypto_sign_keypair Sodium\\crypto_box_seal"),
    row("Sodium\\crypto_pwhash_str Sodium\\crypto_pwhash_scryptsalsa208sha256_str"),
    row("Crypto\\Rand::generate ZMQ::curvekeypair"),
    row("OAuth::getRequestHeader OAuthProvider::generateToken"),
    row("Imagick::addNoiseImage Imagick::addNoiseImageWithAttenuate"),
    row("Imagick::randomThresholdImage Imagick::spreadImage Imagick::spreadImageWithMethod"),
    row("stats_rand_gen_* stats_rand_ranf SVM::crossvalidate"),
];

mod archives;
mod arrays;
mod compression;
mod core;
mod crypto;
mod databases;
mod date;
mod devices;
mod dictionaries;
mod directory_services;
mod exif;
mod files;
mod filter;
mod flash;
mod formats;
mod gd;
mod hash;
mod http;
mod iconv;
mod images;
mod imagick;
mod intl;
mod languages;
mod libxml;
mod mago;
mod mailparse;
mod mbstring;
mod mongodb;
mod monitoring;
mod network;
mod numbers;
mod openssl;
mod passwords;
mod pcntl;
mod posix;
mod processes;
mod queues;
mod random;
mod readline;
mod redis;
mod reflection;
mod remote_calls;
mod response;
mod runtime;
mod scripts;
mod servers;
mod session;
mod shared_memory;
mod sodium;
mod spl;
mod spl_files;
mod statistics;
mod stores;
mod streams;
mod structures;
mod surroundings;
mod swoole;
mod texts;
mod threads;
mod tidy;
mod uuid;
mod uv;
mod values;
mod windows;
mod xdiff;
mod xml;
mod zend;

use super::group::Group;

pub const GROUPS: [&Group; 67] = [
    &archives::GROUP,
    &arrays::GROUP,
    &compression::GROUP,
    &core::GROUP,
    &crypto::GROUP,
    &databases::GROUP,
    &date::GROUP,
    &devices::GROUP,
    &dictionaries::GROUP,
    &directory_services::GROUP,
    &exif::GROUP,
    &files::GROUP,
    &filter::GROUP,
    &flash::GROUP,
    &formats::GROUP,
    &gd::GROUP,
    &hash::GROUP,
    &http::GROUP,
    &iconv::GROUP,
    &images::GROUP,
    &imagick::GROUP,
    &intl::GROUP,
    &languages::GROUP,
    &libxml::GROUP,
    &mago::GROUP,
    &mailparse::GROUP,
    &mbstring::GROUP,
    &mongodb::GROUP,
    &monitoring::GROUP,
    &network::GROUP,
    &numbers::GROUP,
    &openssl::GROUP,
    &passwords::GROUP,
    &pcntl::GROUP,
    &posix::GROUP,
    &processes::GROUP,
    &queues::GROUP,
    &random::GROUP,
    &readline::GROUP,
    &redis::GROUP,
    &reflection::GROUP,
    &remote_calls::GROUP,
    &response::GROUP,
    &runtime::GROUP,
    &scripts::GROUP,
    &servers::GROUP,
    &session::GROUP,
    &shared_memory::GROUP,
    &sodium::GROUP,
    &spl::GROUP,
    &spl_files::GROUP,
    &statistics::GROUP,
    &stores::GROUP,
    &streams::GROUP,
    &structures::GROUP,
    &surroundings::GROUP,
    &swoole::GROUP,
    &texts::GROUP,
    &threads::GROUP,
    &tidy::GROUP,
    &uuid::GROUP,
    &uv::GROUP,
    &values::GROUP,
    &windows::GROUP,
    &xdiff::GROUP,
    &xml::GROUP,
    &zend::GROUP,
];

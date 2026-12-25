use super::super::class::{INPUT, OUTPUT, PURE, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["ffmpeg", "ming"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (
                INPUT,
                &[
                    "ffmpeg_movie::*",
                    "swfbitmap::__construct",
                    "swffont::__construct",
                    "swfmovie::streammp3",
                    "swfsound::__construct",
                    "swfvideostream::__construct",
                ],
            ),
            (OUTPUT, &["ffmpeg_animated_gif::*", "swfmovie::output", "swfmovie::save", "swfmovie::savetofile"]),
            (SHARED_STATE, &["ming_setcubicthreshold", "ming_setscale", "ming_setswfcompression", "ming_useconstants", "ming_useswfversion"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};

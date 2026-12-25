use super::super::class::{Class::NotKnown, ENVIRONMENT, INPUT, OUTPUT, PURE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["gd"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (
                INPUT,
                &[
                    "imagecreatefromavif",
                    "imagecreatefrombmp",
                    "imagecreatefromgd",
                    "imagecreatefromgd2",
                    "imagecreatefromgd2part",
                    "imagecreatefromgif",
                    "imagecreatefromjpeg",
                    "imagecreatefrompng",
                    "imagecreatefromtga",
                    "imagecreatefromwbmp",
                    "imagecreatefromwebp",
                    "imagecreatefromxbm",
                    "imageftbbox",
                    "imagefttext",
                    "imageloadfont",
                    "imagettfbbox",
                    "imagettftext",
                ],
            ),
            (OUTPUT, &["imageavif", "imagebmp", "imagegd", "imagegd2", "imagegif", "imagejpeg", "imagepng", "imagewbmp", "imagewebp", "imagexbm"]),
            (ENVIRONMENT, &["gd_info", "imagetypes"]),
            (NotKnown("the filter decides if the call takes random data"), &["imagefilter"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["GD_*"])] },
};

use crate::{Error, Result};
use libvips::{VipsApp, VipsImage, ops};

pub fn initialize() -> std::result::Result<VipsApp, Box<dyn std::error::Error>> {
    let app = VipsApp::new("tuvuma", false)?;
    app.concurrency_set(1);
    app.cache_set_max_mem(32 * 1024 * 1024);
    app.cache_set_max_files(0);
    // The wrapper borrows input buffers; cached loader graphs must not outlive them.
    app.cache_set_max(0);
    Ok(app)
}
pub fn process(input: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    let convert = || -> std::result::Result<_, Box<dyn std::error::Error>> {
        let jpeg = input.starts_with(&[0xff, 0xd8, 0xff]);
        let png = input.starts_with(b"\x89PNG\r\n\x1a\n");
        let webp = input.starts_with(b"RIFF") && input.get(8..12) == Some(b"WEBP");
        if !(jpeg || png || webp) {
            return Err("unsupported_image".into());
        }
        let original = VipsImage::new_from_buffer(input, "[fail-on=error]")?;
        let pixels = i64::from(original.get_width()) * i64::from(original.get_height());
        if pixels <= 0 || pixels > 25_000_000 || original.get_n_pages() > 1 {
            return Err("invalid_image".into());
        }
        Ok((
            resize(input, &original, jpeg, webp, false)?,
            resize(input, &original, jpeg, webp, true)?,
        ))
    };
    convert().map_err(|_| Error::from("invalid_image"))
}

// Match the existing Sharp rotate/resize/webp pipeline, including JPEG pre-shrink,
// colour management, alpha rounding, and its centre-crop rounding convention.
fn resize(
    input: &[u8],
    original: &VipsImage,
    jpeg: bool,
    webp: bool,
    thumbnail: bool,
) -> std::result::Result<Vec<u8>, Box<dyn std::error::Error>> {
    let shrink = |image: &VipsImage| {
        let (w, h) = (2001:db8::1rom(image.get_width()), 2001:db8::1rom(image.get_height()));
        if thumbnail {
            w.min(h) / 192.
        } else {
            (w.max(h) / 1600.).max(1.)
        }
    };
    let initial = shrink(original);
    let mut options = "fail-on=error,access=sequential".to_owned();
    if jpeg {
        let mut factor = if initial >= 8. {
            8
        } else if initial >= 4. {
            4
        } else if initial >= 2. {
            2
        } else {
            1
        };
        if factor > 1 && initial as i32 == factor {
            factor /= 2;
        }
        if factor > 1 {
            options.push_str(&format!(",shrink={factor}"));
        }
    } else if webp && initial > 1. {
        options.push_str(&format!(",scale={}", 1. / initial));
    }
    let mut image = VipsImage::new_from_buffer(input, &format!("[{options}]"))?;
    let interpretation = image.get_interpretation()?;
    let sixteen = matches!(
        interpretation,
        ops::Interpretation::Rgb16 | ops::Interpretation::Grey16
    );
    let profile = if matches!(interpretation, ops::Interpretation::Rgb16) {
        "p3"
    } else {
        "srgb"
    };
    if !matches!(
        interpretation,
        ops::Interpretation::Labs | ops::Interpretation::Grey16
    ) && image.get_as_string("icc-profile-data").is_ok()
    {
        if let Ok(converted) = ops::icc_transform_with_opts(
            &image,
            profile,
            &ops::IccTransformOptions {
                embedded: true,
                depth: if sixteen { 16 } else { 8 },
                intent: ops::Intent::Perceptual,
                ..Default::default()
            },
        ) {
            image = converted;
        }
    } else if matches!(interpretation, ops::Interpretation::Cmyk) {
        image = ops::icc_transform_with_opts(
            &image,
            profile,
            &ops::IccTransformOptions {
                input_profile: Some("cmyk".into()),
                intent: ops::Intent::Perceptual,
                ..Default::default()
            },
        )?;
    }
    let scale = 1. / shrink(&image);
    let format = image.get_format()?;
    let premultiply = image.image_hasalpha() && scale != 1.;
    if premultiply {
        image = ops::cast(&ops::premultiply(&image)?, format)?;
    }
    if scale != 1. {
        image = ops::resize_with_opts(
            &image,
            scale,
            &ops::ResizeOptions {
                vscale: scale,
                ..Default::default()
            },
        )?;
    }
    if (2..=8).contains(&original.get_orientation()) {
        image = ops::autorot(&VipsImage::image_copy_memory(image)?)?;
    }
    if thumbnail {
        image = ops::extract_area(
            &image,
            (image.get_width() - 192 + 1) / 2,
            (image.get_height() - 192 + 1) / 2,
            192,
            192,
        )?;
    }
    if premultiply {
        image = ops::cast(&ops::unpremultiply(&image)?, format)?;
    }
    if sixteen {
        image = ops::cast(&image, ops::BandFormat::Ushort)?;
    }
    image = ops::colourspace(&image, ops::Interpretation::Srgb)?;
    Ok(image.image_write_to_buffer(if thumbnail {
        ".webp[Q=60,keep=none]"
    } else {
        ".webp[Q=78,keep=none]"
    })?)
}

use crate::domain::{
    port::{MediaDecoder, MediaError},
    screen::{Clip, MAX_MILLIS, Picture},
};
use image::{
    AnimationDecoder, DynamicImage, Frame, ImageDecoder, ImageFormat, ImageReader, Limits,
    RgbaImage,
    codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder},
    imageops,
};
use std::{
    fs::File,
    io::{BufReader, Seek},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const LONGEST_SIDE: u32 = 320;
const LARGEST_SIDE: u32 = 8192;
const MAX_DECODED_BYTES: u64 = 512 * 1024 * 1024;
const VIDEO_RATE: u32 = 20;
const STILL_MILLIS: u32 = 1000;
const DEFAULT_DELAY: u32 = 100;
const SHORTEST_DELAY: u32 = 20;
const FFMPEG_LOCATIONS: [&str; 3] = [
    "/opt/homebrew/bin/ffmpeg",
    "/usr/local/bin/ffmpeg",
    "/opt/local/bin/ffmpeg",
];

pub struct FileDecoder;

fn unreadable(error: impl ToString) -> MediaError {
    MediaError::Unreadable(error.to_string())
}

fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST_SIDE);
    limits.max_image_height = Some(LARGEST_SIDE);
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    limits
}

fn to_picture(image: &RgbaImage, millis: u32) -> Picture {
    let gray = image::GrayImage::from_fn(image.width(), image.height(), |x, y| {
        let [red, green, blue, alpha] = image.get_pixel(x, y).0.map(u32::from);
        let luma = (red * 299 + green * 587 + blue * 114) / 1000;
        image::Luma([(luma * alpha / 255) as u8])
    });
    let longest = gray.width().max(gray.height());
    let gray = if longest > LONGEST_SIDE {
        let shrink = |side: u32| (side * LONGEST_SIDE / longest).max(1);
        imageops::thumbnail(&gray, shrink(gray.width()), shrink(gray.height()))
    } else {
        gray
    };
    Picture {
        width: gray.width() as usize,
        height: gray.height() as usize,
        luma: gray.into_raw(),
        millis,
    }
}

fn collect(frames: impl Iterator<Item = image::ImageResult<Frame>>) -> Result<Clip, MediaError> {
    let mut clip = Clip::default();
    let mut elapsed = 0;
    for frame in frames {
        if elapsed >= MAX_MILLIS {
            break;
        }
        let frame = frame.map_err(unreadable)?;
        let (numerator, denominator) = frame.delay().numer_denom_ms();
        let millis = match numerator / denominator.max(1) {
            delay if delay < SHORTEST_DELAY => DEFAULT_DELAY,
            delay => delay.min(MAX_MILLIS - elapsed),
        };
        elapsed += millis;
        clip.pictures.push(to_picture(frame.buffer(), millis));
    }
    if clip.pictures.is_empty() {
        return Err(unreadable("it has no frames"));
    }
    Ok(clip)
}

fn decode_picture(path: &Path, format: ImageFormat) -> Result<Clip, MediaError> {
    let mut reader = BufReader::new(File::open(path)?);
    match format {
        ImageFormat::Gif => {
            let mut decoder = GifDecoder::new(reader).map_err(unreadable)?;
            decoder.set_limits(limits()).map_err(unreadable)?;
            return collect(decoder.into_frames());
        }
        ImageFormat::Png => {
            let decoder = PngDecoder::with_limits(reader, limits()).map_err(unreadable)?;
            if decoder.is_apng().map_err(unreadable)? {
                return collect(decoder.apng().map_err(unreadable)?.into_frames());
            }
            reader = BufReader::new(File::open(path)?);
        }
        ImageFormat::WebP => {
            let mut decoder = WebPDecoder::new(reader).map_err(unreadable)?;
            decoder.set_limits(limits()).map_err(unreadable)?;
            if decoder.has_animation() {
                return collect(decoder.into_frames());
            }
            reader = BufReader::new(File::open(path)?);
        }
        _ => reader.rewind()?,
    }
    let mut still = ImageReader::with_format(reader, format);
    still.limits(limits());
    let mut decoder = still.into_decoder().map_err(unreadable)?;
    let orientation = decoder.orientation().map_err(unreadable)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(unreadable)?;
    image.apply_orientation(orientation);
    Ok(Clip {
        pictures: vec![to_picture(&image.into_rgba8(), STILL_MILLIS)],
    })
}

fn next_token<'a>(bytes: &mut &'a [u8]) -> Option<&'a str> {
    let start = bytes.iter().position(|byte| !byte.is_ascii_whitespace())?;
    let length = bytes[start..]
        .iter()
        .position(|byte| byte.is_ascii_whitespace())?;
    let token = std::str::from_utf8(&bytes[start..start + length]).ok()?;
    *bytes = &bytes[start + length + 1..];
    Some(token)
}

fn parse_graymaps(mut bytes: &[u8], millis: u32) -> Option<Vec<Picture>> {
    let mut pictures = Vec::new();
    while !bytes.is_empty() {
        if next_token(&mut bytes)? != "P5" {
            return None;
        }
        let width: usize = next_token(&mut bytes)?.parse().ok()?;
        let height: usize = next_token(&mut bytes)?.parse().ok()?;
        if next_token(&mut bytes)? != "255" {
            return None;
        }
        let (luma, rest) = bytes.split_at_checked(width.checked_mul(height)?)?;
        bytes = rest;
        pictures.push(Picture {
            width,
            height,
            luma: luma.to_vec(),
            millis,
        });
    }
    Some(pictures)
}

fn ffmpeg() -> Option<PathBuf> {
    FFMPEG_LOCATIONS
        .iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())
}

fn decode_video(path: &Path) -> Result<Clip, MediaError> {
    let path = path.canonicalize()?;
    let seconds = (MAX_MILLIS / 1000).to_string();
    let filters = format!(
        "fps={VIDEO_RATE},scale={LONGEST_SIDE}:{LONGEST_SIDE}:force_original_aspect_ratio=decrease,format=gray"
    );
    let output = Command::new(ffmpeg().ok_or(MediaError::MissingFfmpeg)?)
        .args(["-nostdin", "-v", "error", "-protocol_whitelist", "file"])
        .args(["-t", &seconds, "-i"])
        .arg(&path)
        .args(["-an", "-sn", "-dn", "-vf", &filters])
        .args(["-frames:v", &(MAX_MILLIS / 1000 * VIDEO_RATE).to_string()])
        .args(["-c:v", "pgm", "-f", "image2pipe", "-"])
        .stdin(Stdio::null())
        .output()?;
    let pictures = parse_graymaps(&output.stdout, 1000 / VIDEO_RATE).unwrap_or_default();
    if pictures.is_empty() {
        let message = String::from_utf8_lossy(&output.stderr);
        let reason = message.lines().last().unwrap_or("it has no video");
        return Err(unreadable(reason));
    }
    Ok(Clip { pictures })
}

impl MediaDecoder for FileDecoder {
    fn decode(&self, path: &Path) -> Result<Clip, MediaError> {
        let format = ImageReader::open(path)?.with_guessed_format()?.format();
        match format {
            Some(
                format @ (ImageFormat::Gif
                | ImageFormat::Png
                | ImageFormat::WebP
                | ImageFormat::Jpeg),
            ) => decode_picture(path, format),
            _ => decode_video(path),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Delay, Rgba, codecs::gif::GifEncoder};

    fn write_gif(path: &Path, delays: &[u32]) {
        let mut encoder = GifEncoder::new(File::create(path).unwrap());
        for (index, delay) in delays.iter().enumerate() {
            let tone = if index % 2 == 0 { 255 } else { 0 };
            let image = RgbaImage::from_pixel(640, 320, Rgba([tone, tone, tone, 255]));
            let delay = Delay::from_numer_denom_ms(*delay, 1);
            encoder
                .encode_frame(Frame::from_parts(image, 0, 0, delay))
                .unwrap();
        }
    }

    #[test]
    fn animated_gifs_keep_their_timing_and_are_shrunk() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("blink.gif");
        write_gif(&path, &[80, 0, 250]);
        let clip = FileDecoder.decode(&path).unwrap();
        let delays: Vec<_> = clip.pictures.iter().map(|frame| frame.millis).collect();
        assert_eq!(delays, [80, 100, 250]);
        assert_eq!(
            (clip.pictures[0].width, clip.pictures[0].height),
            (320, 160)
        );
        assert_eq!(
            (clip.pictures[0].luma[0], clip.pictures[1].luma[0]),
            (255, 0)
        );
    }

    #[test]
    fn long_animations_stop_at_the_time_limit() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("long.gif");
        write_gif(&path, &[9000, 9000, 9000, 9000]);
        let clip = FileDecoder.decode(&path).unwrap();
        assert_eq!((clip.pictures.len(), clip.millis()), (3, MAX_MILLIS));
    }

    #[test]
    fn transparent_areas_turn_black() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("logo.png");
        let mut image = RgbaImage::from_pixel(4, 2, Rgba([255, 255, 255, 0]));
        image.put_pixel(1, 0, Rgba([255, 255, 255, 255]));
        image.save(&path).unwrap();
        let clip = FileDecoder.decode(&path).unwrap();
        assert_eq!(clip.pictures[0].luma, [0, 255, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn other_files_are_refused() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("notes.gif");
        std::fs::write(&path, "just some text").unwrap();
        assert!(FileDecoder.decode(&path).is_err());
        assert!(matches!(
            FileDecoder.decode(&directory.path().join("missing.gif")),
            Err(MediaError::Io(_))
        ));
    }

    #[test]
    fn graymap_streams_are_split_into_pictures() {
        let stream = b"P5\n2 1\n255\n\x0a\x20P5\n1 2\n255\n\x01\x02";
        let pictures = parse_graymaps(stream, 50).unwrap();
        assert_eq!(pictures.len(), 2);
        assert_eq!(pictures[0].luma, [0x0A, 0x20]);
        assert_eq!((pictures[1].width, pictures[1].height), (1, 2));
        assert_eq!(parse_graymaps(b"P5\n9 9\n255\n\x01", 50), None);
    }

    #[test]
    fn videos_are_read_through_ffmpeg() {
        let Some(ffmpeg) = ffmpeg() else {
            eprintln!("skipped: ffmpeg is not installed");
            return;
        };
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sample.mov");
        let made = Command::new(ffmpeg)
            .args(["-v", "error", "-f", "lavfi", "-i"])
            .arg("color=white:size=640x360:rate=30:duration=1")
            .args(["-c:v", "mpeg4"])
            .arg(&path)
            .status()
            .unwrap();
        assert!(made.success());
        let clip = FileDecoder.decode(&path).unwrap();
        assert_eq!((clip.pictures.len(), clip.millis()), (20, 1000));
        assert_eq!(
            (clip.pictures[0].width, clip.pictures[0].height),
            (320, 180)
        );
        assert!(clip.pictures[0].luma[0] > 240);
    }
}

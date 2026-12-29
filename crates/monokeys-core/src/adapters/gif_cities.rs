use crate::domain::port::{GifSearch, WebError};
use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

const SEARCH: &str = "https://gifcities.org/search";
const FILES: &str = "https://blob.gifcities.org/gifcities/";
const PAGE: usize = 60;
const ID_LENGTH: usize = 32;
const SMALLEST_SIDE: u32 = 20;
const LARGEST_SIDE: u32 = 400;
const LARGEST_FILE: &str = "1500000";
const LARGEST_PAGE: &str = "4000000";
const SECONDS: &str = "20";

pub struct GifCities;

fn curl(limit: &str, arguments: &[&str]) -> io::Result<Output> {
    Command::new("/usr/bin/curl")
        .args(["-q", "--silent", "--fail", "--proto", "=https"])
        .args(["--user-agent", "MonoKeys", "--max-time", SECONDS])
        .args(["--max-filesize", limit])
        .args(arguments)
        .stdin(Stdio::null())
        .output()
}

fn is_id(text: &str) -> bool {
    text.len() == ID_LENGTH
        && text
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
}

fn number(tag: &str, name: &str) -> Option<u32> {
    let (_, rest) = tag.split_once(&format!("{name}=\""))?;
    rest.split_once('"')?.0.parse().ok()
}

fn fits(width: u32, height: u32) -> bool {
    let sides = SMALLEST_SIDE..=LARGEST_SIDE;
    sides.contains(&width) && sides.contains(&height) && height * 3 >= width
}

fn read_results(page: &str) -> Vec<String> {
    let mut found = Vec::new();
    for tag in page.split("<img ").skip(1) {
        let tag = tag.split('>').next().unwrap_or_default();
        let id = tag
            .split_once(FILES)
            .and_then(|(_, rest)| rest.split_once(".gif"))
            .map(|(id, _)| id)
            .filter(|id| is_id(id));
        if let (Some(id), Some(width), Some(height)) =
            (id, number(tag, "width"), number(tag, "height"))
            && fits(width, height)
            && !found.iter().any(|known| known == id)
        {
            found.push(id.to_owned());
        }
    }
    found
}

fn is_small_gif(path: &Path) -> bool {
    image::ImageReader::open(path)
        .and_then(|reader| reader.with_guessed_format())
        .ok()
        .filter(|reader| reader.format() == Some(image::ImageFormat::Gif))
        .and_then(|reader| reader.into_dimensions().ok())
        .is_some_and(|(width, height)| fits(width, height))
}

impl GifSearch for GifCities {
    fn search(&self, theme: &str, page: usize) -> Result<Vec<String>, WebError> {
        let answer = curl(
            LARGEST_PAGE,
            &[
                "--get",
                "--data-urlencode",
                &format!("q={theme}"),
                "--data",
                &format!("offset={}", page * PAGE),
                "--data",
                &format!("page_size={PAGE}"),
                "--url",
                SEARCH,
            ],
        )
        .map_err(|_| WebError::Unreachable)?;
        if !answer.status.success() {
            return Err(WebError::Unreachable);
        }
        Ok(read_results(&String::from_utf8_lossy(&answer.stdout)))
    }

    fn fetch(&self, ids: &[String], folder: &Path) -> Vec<PathBuf> {
        let files: Vec<(String, PathBuf)> = ids
            .iter()
            .filter(|id| is_id(id))
            .map(|id| (format!("{FILES}{id}.gif"), folder.join(format!("{id}.gif"))))
            .collect();
        let mut arguments = vec!["--parallel", "--parallel-max", "4"];
        for (address, path) in &files {
            let Some(path) = path.to_str() else {
                return Vec::new();
            };
            arguments.extend(["--url", address, "--output", path]);
        }
        if files.is_empty() || curl(LARGEST_FILE, &arguments).is_err() {
            return Vec::new();
        }
        files
            .into_iter()
            .map(|(_, path)| path)
            .filter(|path| is_small_gif(path))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "27SD45HGLTVBH6KWMMUNZARHPBRHMMBQ";
    const TWO: &str = "2E3D35FUPOT7DZHR6JCCBNU47UKHXYFY";

    #[test]
    fn only_files_of_a_useful_size_are_listed_once() {
        let tag = |id: &str, width: u32, height: u32| {
            format!("<a><img width=\"{width}\" height=\"{height}\" src=\"{FILES}{id}.gif\"></a>")
        };
        let page = [
            tag(ONE, 44, 46),
            tag(ONE, 44, 46),
            tag(TWO, 468, 60),
            tag("../../etc/passwd", 40, 40),
            "<img src=\"/static/logo.svg\">".into(),
            format!("<img width=\"40\" height=\"40\" src=\"https://example.com/{TWO}.gif\">"),
        ]
        .concat();
        assert_eq!(read_results(&page), [ONE]);
        assert!(read_results("<html>changed</html>").is_empty());
    }

    #[test]
    fn a_file_that_is_not_a_small_gif_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("one.gif");
        std::fs::write(&path, "<html>").unwrap();
        assert!(!is_small_gif(&path));
        let mut huge = b"GIF89a".to_vec();
        huge.extend([0xFF, 0x1F, 0xFF, 0x1F, 0, 0, 0]);
        std::fs::write(&path, huge).unwrap();
        assert!(!is_small_gif(&path));
        assert!(
            GifCities
                .fetch(&["not an id".into()], folder.path())
                .is_empty()
        );
    }
}

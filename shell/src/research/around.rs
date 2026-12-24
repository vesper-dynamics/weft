//! Local-only neighbors for the last /find page. Retain coordinates and file
//! identity, never a file handle, source text, query or permission to transmit.
use crate::{local, panel};
use anyhow::{Context, Result, ensure};
use std::{
    fs::File,
    os::unix::fs::{FileExt, MetadataExt},
    path::PathBuf,
};
use weft::evidence::{Location, Page, RECORD_LIMIT, excerpt};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Version {
    device: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl Version {
    pub(super) fn read(file: &File) -> Result<Self> {
        let m = file.metadata()?;
        Ok(Self {
            device: m.dev(),
            inode: m.ino(),
            size: m.len(),
            modified: (m.mtime(), m.mtime_nsec()),
            changed: (m.ctime(), m.ctime_nsec()),
        })
    }

    fn verify(self, file: &File) -> Result<()> {
        ensure!(Self::read(file)? == self, "source changed · repeat /find");
        Ok(())
    }
}

pub struct Bookmarks {
    path: PathBuf,
    version: Version,
    hits: Vec<(u64, Location)>,
}

impl Bookmarks {
    pub(super) fn new(path: PathBuf, version: Version, page: &Page) -> Self {
        let hits = page
            .hits
            .iter()
            .filter_map(|h| Some((h.line, h.location?)))
            .collect();
        Self {
            path,
            version,
            hits,
        }
    }

    pub async fn show(&self, args: &str) -> Result<()> {
        let mut fields = args.split_whitespace();
        let number = fields
            .next()
            .context("use /around LINE [RADIUS]")?
            .parse::<u64>()?;
        let radius = fields.next().unwrap_or("3").parse::<usize>()?;
        ensure!(
            radius <= 8 && fields.next().is_none(),
            "use /around LINE [0–8]"
        );
        let (_, location) = *self
            .hits
            .iter()
            .find(|(n, _)| *n == number)
            .context("choose a displayed line number from the last /find")?;
        let path = self.path.clone();
        let version = self.version;
        let text = tokio::task::spawn_blocking(move || {
            let file = local::regular(&path)?;
            version.verify(&file)?;
            ensure!(
                location.offset < version.size,
                "source has no stable byte range"
            );
            // Include one extra byte on the left to disambiguate a record
            // that exactly fills the entire preceding window.
            let start = location
                .offset
                .saturating_sub((radius * RECORD_LIMIT + 1) as u64);
            let end = version
                .size
                .min(location.offset + ((radius + 1) * RECORD_LIMIT) as u64);
            let mut data = vec![0; (end - start) as usize];
            file.read_exact_at(&mut data, start)?;
            version.verify(&file)?;
            let index = (location.offset - start) as usize;
            window(
                &data[..index],
                &data[index..],
                start == 0,
                end == version.size,
                number,
                location.anchor,
                radius,
            )
        })
        .await??;
        panel::heading(&format!("Local context · line {number} · radius {radius}"))?;
        panel::line(&text)
    }
}

fn window(
    mut left: &[u8],
    mut right: &[u8],
    beginning: bool,
    end: bool,
    number: u64,
    anchor: usize,
    radius: usize,
) -> Result<String> {
    let newline = |byte: &u8| *byte == b'\n';
    // Neither edge of a byte window is necessarily a real record boundary.
    // Discard partial records instead of presenting fragments as full lines.
    if !beginning {
        left = left
            .iter()
            .position(newline)
            .map_or(&[], |i| &left[i + 1..]);
    }
    if !end {
        right = right
            .iter()
            .rposition(newline)
            .map_or(&[], |i| &right[..=i]);
    }
    let before: Vec<_> = left.split_inclusive(newline).rev().take(radius).collect();
    let after: Vec<_> = right.split_inclusive(newline).take(radius + 1).collect();
    ensure!(
        !after.is_empty() && number > before.len() as u64,
        "invalid source coordinates"
    );
    let mut rows = Vec::new();
    if !beginning && before.len() < radius {
        rows.push("… earlier context exceeded byte limit".to_owned());
    }
    let first = number - before.len() as u64;
    for (i, raw) in before
        .into_iter()
        .rev()
        .chain(after.iter().copied())
        .enumerate()
    {
        let n = first + i as u64;
        let mark = if n == number { "→" } else { " " };
        let text = if raw.len() <= RECORD_LIMIT
            && !raw.contains(&0)
            && let Ok(line) = std::str::from_utf8(raw)
        {
            let line = line.trim_end_matches(['\n', '\r']);
            let index = if n == number { anchor } else { 0 };
            ensure!(line.is_char_boundary(index), "invalid source coordinates");
            excerpt(line, index)
        } else {
            ensure!(n != number, "matched record is no longer readable");
            "[skipped binary or oversized record]".to_owned()
        };
        rows.push(format!("{mark} {n}  {text}"));
    }
    if !end && after.len() < radius + 1 {
        rows.push("… later context exceeded byte limit".to_owned());
    }
    Ok(rows.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_boundaries_include_empty_lines_and_an_unterminated_last_record() {
        let out = window(b"old\nfirst\r\n\n", b"target\nlast", true, true, 4, 0, 2).unwrap();
        assert_eq!(out, "  2  first\n  3  \n→ 4  target\n  5  last");
        let empty = window(b"", b"\n", true, true, 1, 0, 0).unwrap();
        assert_eq!(empty, "→ 1  ");
    }

    #[test]
    fn truncated_edges_binary_neighbors_and_late_unicode_anchors() {
        let line = format!("{}MATCH\npartial", "文".repeat(400));
        let out = window(
            b"fragment\n\xff\n",
            line.as_bytes(),
            false,
            false,
            10,
            1200,
            2,
        )
        .unwrap();
        assert!(out.contains("9  [skipped binary"));
        assert!(out.contains("MATCH"));
        assert!(!out.contains("partial") && !out.contains("fragment"));
        assert!(out.contains("earlier context") && out.contains("later context"));
        assert!(window(b"", line.as_bytes(), true, true, 1, 1199, 2).is_err());
    }
}

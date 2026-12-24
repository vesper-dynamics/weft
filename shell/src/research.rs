//! A human names the source and query. Only a bounded candidate page may
//! leave the local scanner. A model never picks a path, pattern or command.
mod around;
use crate::{local, panel};
use anyhow::{Context, Result, ensure};
pub use around::Bookmarks;
use around::Version;
use std::{io::BufReader, path::Path, time::Duration};
use weft::evidence::{Page, Query};

/// Keep a literal-match apostrophe single inside a filter. Retain quote
/// pairing in the path, the question and all ordinary shell input.
pub fn in_filter(text: &str, cursor: usize) -> bool {
    let Some(prefix) = text.get(..cursor) else {
        return false;
    };
    let Some((verb, args)) = prefix.split_once(' ') else {
        return false;
    };
    if !matches!(verb, "/find" | "/research") {
        return false;
    }
    let Some(rest) = args.trim_start().strip_prefix("filter ") else {
        return false;
    };
    let rest = rest.trim_start();
    let path = if rest.starts_with("--from=") {
        let Some((_, path)) = rest.split_once(' ') else {
            return false;
        };
        path.trim_start()
    } else {
        rest
    };
    let Ok((_, term)) = local::path_argument(path) else {
        return false;
    };
    (term.is_some() || path.ends_with(char::is_whitespace))
        && (verb == "/find" || !term.is_some_and(|s| s.contains(" -- ") || s.ends_with(" --")))
}

/// A quoted filename is a literal path. Never pass a search expression or
/// filename through Brush expansion, even if it contains shell syntax.
fn specification(args: &str) -> Result<(Query, &str, u64)> {
    let (mode, rest) = args.split_once(' ').context("missing path")?;
    let (from, rest) = if let Some(offset) = rest.trim_start().strip_prefix("--from=") {
        let (line, rest) = offset.split_once(' ').context("missing path")?;
        let from = line.parse::<u64>()?;
        ensure!(from > 0, "line numbers start at one");
        (from, rest)
    } else {
        (1, rest)
    };
    let (path, tail) = local::path_argument(rest)?;
    let term = tail.context("missing pattern")?;
    Ok((
        Query::new(mode, term).map_err(anyhow::Error::msg)?,
        path,
        from,
    ))
}

/// A dropped JoinHandle alone leaves a blocking scan running. Link its reader
/// to the lifetime of the foreground request so cancellation stops at the next
/// buffer refill, even if the next prompt is already displaying.
struct Reader<'a> {
    file: &'a std::fs::File,
    live: tokio::sync::oneshot::Sender<()>,
}

impl std::io::Read for Reader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.live.is_closed() {
            return Err(std::io::Error::other("search cancelled"));
        }
        self.file.read(buf)
    }
}

#[cfg(feature = "ai")]
pub async fn scan(cwd: &Path, args: &str, objective: &str) -> Result<Page> {
    Ok(search(cwd, args, Some(objective)).await?.0)
}

async fn search(cwd: &Path, args: &str, objective: Option<&str>) -> Result<(Page, Bookmarks)> {
    let (query, path, from) = specification(args)?;
    let path = cwd.join(path);
    let file = local::regular(&path)?;
    let before = Version::read(&file)?;
    let objective = objective.map(str::to_owned);
    let (live, _receiver) = tokio::sync::oneshot::channel();
    tokio::task::spawn_blocking(move || {
        let reader = BufReader::new(Reader { file: &file, live });
        let page = query.search(
            reader,
            from,
            1 << 30,
            Duration::from_secs(3),
            objective.as_deref(),
        )?;
        ensure!(
            before == Version::read(&file)?,
            "source changed during search"
        );
        let marks = Bookmarks::new(path, before, &page);
        Ok((page, marks))
    })
    .await?
}

pub async fn display(
    cwd: &Path,
    args: &str,
    metrics: &mut crate::diagnostics::Metrics,
) -> Result<Option<Bookmarks>> {
    let (page, marks) = search(cwd, args, None).await?;
    metrics.scan(&page);
    let complete = metrics.complete;
    panel::heading(&format!(
        "{} matches from line {} · {} shown · {} bytes · {} · {} skipped",
        page.matches,
        page.from_line,
        page.hits.len(),
        page.scanned,
        if complete { "complete" } else { "partial" },
        page.skipped
    ))?;
    for hit in page.hits {
        let score = hit
            .similarity
            .map_or_else(String::new, |n| format!("{n}%  "));
        panel::line(&format!("{}  {score}{}", hit.line, hit.excerpt))?
    }
    if page.matches > 0 {
        panel::line("/around LINE [RADIUS] · inspect nearby lines locally")?;
        return Ok(Some(marks));
    }
    Ok(None)
}

#[test]
fn source_syntax_is_literal() {
    let (_, path, from) = specification("literal --from=72 'log $(id)' two words").unwrap();
    assert_eq!((path, from), ("log $(id)", 72));
    assert!(specification("regex --from=0 log .").is_err());
    assert!(specification("fuzzy 'unfinished path").is_err());
}

#[test]
fn filter_quotes_are_literal_only_in_an_expression() {
    let filter = |s: &str| in_filter(s, s.len());
    assert!(filter("/find filter --from=2 'with spaces' "));
    assert!(filter("/research filter events abc | "));
    assert!(!filter("/find filter "));
    assert!(!filter(" /find filter events "));
    assert!(!filter("/find literal events "));
    assert!(!filter("/research filter events abc -- How many "));
}

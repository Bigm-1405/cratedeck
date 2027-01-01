//! The yt-dlp runner, checked against small scripts that stand in for yt-dlp.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use cratedeck_audio::{ResolveError, YtDlp};

fn fake(name: &str, time_limit: Duration) -> YtDlp {
    YtDlp {
        program: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fake")
            .join(name),
        deno: None,
        time_limit,
    }
}

/// A process that is gone, or dead and waiting to be collected.
fn is_dead(pid: &str) -> bool {
    match fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => stat
            .rsplit_once(") ")
            .is_some_and(|(_, rest)| rest.starts_with('Z')),
        Err(_) => true,
    }
}

#[tokio::test]
async fn the_link_reaches_the_program_as_data_after_the_separator() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("arguments");
    let link = format!(
        "https://example.com/?a=1&b=$(id);--exec=x&file={}",
        file.display()
    );

    let media = fake("record-args.sh", Duration::from_secs(20))
        .resolve(&link)
        .await
        .unwrap();

    assert_eq!(media.title, "Fake");
    let arguments = fs::read_to_string(file).unwrap();
    let arguments: Vec<_> = arguments.lines().collect();
    assert_eq!(arguments[arguments.len() - 2..], ["--", link.as_str()]);
    assert!(arguments.contains(&"--ignore-config"));
}

#[tokio::test]
async fn text_that_is_not_a_link_never_reaches_the_program() {
    // The program does not exist, so reaching it would give an I/O error instead.
    let ytdlp = fake("missing", Duration::from_secs(5));
    for text in [
        "--update-to=someone/repo",
        "ytsearch:x",
        "file:///etc/passwd",
    ] {
        assert!(matches!(
            ytdlp.resolve(text).await,
            Err(ResolveError::NotALink)
        ));
    }
}

#[tokio::test]
async fn taking_too_long_kills_the_program_and_its_children() {
    let folder = tempfile::tempdir().unwrap();
    let file: PathBuf = folder.path().join("child");
    let link = format!("https://example.com/?file={}", file.display());

    let started = Instant::now();
    let result = fake("hang.sh", Duration::from_secs(1)).resolve(&link).await;

    assert!(matches!(result, Err(ResolveError::TimedOut)));
    assert!(started.elapsed() < Duration::from_secs(10));
    let child = fs::read_to_string(file).unwrap().trim().to_owned();
    for _ in 0..50 {
        if is_dead(&child) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the child process {child} is still running");
}

#[tokio::test]
async fn the_error_line_is_passed_on() {
    let result = fake("fail.sh", Duration::from_secs(20))
        .resolve("https://example.com/")
        .await;
    match result {
        Err(ResolveError::Failed(line)) => {
            assert_eq!(line, "ERROR: [youtube] abc123: Video unavailable");
        }
        other => panic!("unexpected result: {other:?}"),
    }
}

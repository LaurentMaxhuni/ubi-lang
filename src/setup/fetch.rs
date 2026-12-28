//! Downloads and unpacks tools. Nothing is left behind unless it is complete.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

type Bytes<'a> = &'a mut dyn FnMut(&[u8], Option<u64>) -> Result<(), String>;

/// Streams `url` into `each` until it ends or `stop` turns true.
fn get(url: &str, stop: &dyn Fn() -> bool, each: Bytes) -> Result<(), String> {
    // Tests serve from this machine. Everything else must be encrypted,
    // including wherever it redirects to.
    let local = cfg!(test) && url.starts_with("http://127.0.0.1:");
    if !local && !url.starts_with("https://") {
        return Err(format!("{url} is not an HTTPS address"));
    }
    let failed = |error: reqwest::Error| format!("cannot download {url}: {error}");
    let transfer = async {
        let client = reqwest::Client::builder()
            .https_only(!local)
            .user_agent("ubi-setup")
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(60))
            .build()
            .map_err(failed)?;
        let mut response = client.get(url).send().await.map_err(failed)?;
        if !response.status().is_success() {
            return Err(format!("cannot download {url}: {}", response.status()));
        }
        let total = response.content_length();
        while let Some(chunk) = response.chunk().await.map_err(failed)? {
            each(&chunk, total)?;
        }
        Ok(())
    };
    let stopped = async {
        while !stop() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?
        .block_on(async {
            tokio::select! {
                result = transfer => result,
                () = stopped => Err("stopped".into()),
            }
        })
}

pub fn text(url: &str) -> Result<String, String> {
    text_until(&super::stopped, url)
}

pub fn text_within(url: &str, limit: Duration) -> Result<String, String> {
    let deadline = Instant::now() + limit;
    text_until(&|| Instant::now() > deadline, url)
}

fn text_until(stop: &dyn Fn() -> bool, url: &str) -> Result<String, String> {
    let mut bytes = Vec::new();
    get(url, stop, &mut |chunk, _| {
        bytes.extend_from_slice(chunk);
        if bytes.len() > 8 << 20 {
            return Err(format!("{url} is unexpectedly large"));
        }
        Ok(())
    })?;
    String::from_utf8(bytes).map_err(|_| format!("{url} is not text"))
}

pub fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().map_or_else(OsString::new, OsString::from);
    name.push(suffix);
    path.with_file_name(name)
}

/// Saves `url` to `to` once its SHA-256 matches.
pub fn download(
    url: &str,
    sha256: &str,
    to: &Path,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<(), String> {
    download_until(&super::stopped, url, sha256, to, progress)
}

fn download_until(
    stop: &dyn Fn() -> bool,
    url: &str,
    sha256: &str,
    to: &Path,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<(), String> {
    let part = beside(to, ".part");
    let failed = |error: std::io::Error| format!("cannot write {}: {error}", part.display());
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    let result = (|| {
        let mut file = File::create(&part).map_err(failed)?;
        let (mut hash, mut done) = (Sha256::new(), 0);
        get(url, stop, &mut |chunk, total| {
            file.write_all(chunk).map_err(failed)?;
            hash.update(chunk);
            done += chunk.len() as u64;
            progress(done, total);
            Ok(())
        })?;
        file.sync_all().map_err(failed)?;
        drop(file);
        let actual: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if !actual.eq_ignore_ascii_case(sha256.trim()) {
            return Err(format!("the checksum of {url} does not match"));
        }
        fs::rename(&part, to).map_err(failed)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

/// Unpacks a `.zip` or `.tar.gz` as the folder `to`, replacing it. An archive
/// holding one folder contributes that folder's contents.
pub fn extract(archive: &Path, to: &Path) -> Result<(), String> {
    let failed =
        |error: &dyn std::fmt::Display| format!("cannot unpack {}: {error}", archive.display());
    let part = beside(to, ".part");
    let old = beside(to, ".old");
    for leftover in [&part, &old] {
        if leftover.exists() {
            fs::remove_dir_all(leftover).map_err(|e| failed(&e))?;
        }
    }
    fs::create_dir_all(&part).map_err(|e| failed(&e))?;
    let result = (|| {
        let file = File::open(archive).map_err(|e| failed(&e))?;
        if archive
            .extension()
            .is_some_and(|extension| extension == "zip")
        {
            let mut zip = zip::ZipArchive::new(file).map_err(|e| failed(&e))?;
            zip.extract(&part).map_err(|e| failed(&e))?;
        } else {
            let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
            for entry in tar.entries().map_err(|e| failed(&e))? {
                let mut entry = entry.map_err(|e| failed(&e))?;
                if !entry.unpack_in(&part).map_err(|e| failed(&e))? {
                    return Err(failed(&"an entry points outside the archive"));
                }
            }
        }
        let entries: Vec<_> = fs::read_dir(&part)
            .and_then(Iterator::collect)
            .map_err(|e| failed(&e))?;
        let root = match entries.as_slice() {
            [only] if only.path().is_dir() => only.path(),
            _ => part.clone(),
        };
        if to.exists() {
            fs::rename(to, &old).map_err(|e| failed(&e))?;
        }
        if let Err(error) = fs::rename(&root, to) {
            let _ = fs::rename(&old, to);
            return Err(failed(&error));
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&part);
    let _ = fs::remove_dir_all(&old);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::cell::Cell;
    use std::fs;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::PathBuf;

    /// Answers one request with `body`, claiming `length` bytes.
    fn serve(status: &str, body: &[u8], length: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file.zip", listener.local_addr().unwrap());
        let head =
            format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
        let body = body.to_owned();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 2048]);
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        });
        url
    }

    fn sum(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ubi fetch é {name} {}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn is_empty(dir: &Path) -> bool {
        fs::read_dir(dir).unwrap().next().is_none()
    }

    #[test]
    fn a_verified_download_is_kept() {
        let dir = folder("good");
        let seen = Cell::new((0, None));
        let url = serve("200 OK", b"hello", 5);
        let to = dir.join("file");
        download(&url, &sum(b"hello").to_uppercase(), &to, &|done, total| {
            seen.set((done, total))
        })
        .unwrap();
        assert_eq!(fs::read(&to).unwrap(), b"hello");
        assert_eq!(seen.get(), (5, Some(5)));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bad_downloads_leave_nothing() {
        let dir = folder("bad");
        let to = dir.join("file");
        let get = |url: &str| download(url, &sum(b"hello"), &to, &|_, _| {}).unwrap_err();
        assert!(get(&serve("200 OK", b"hacked", 6)).contains("checksum"));
        assert!(is_empty(&dir));
        get(&serve("200 OK", b"hel", 5));
        assert!(is_empty(&dir));
        assert!(get(&serve("404 Not Found", b"hello", 5)).contains("404"));
        assert!(is_empty(&dir));
        assert!(get("http://example.com/file.zip").contains("HTTPS"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn stopping_ends_a_stalled_download_and_cleans_up() {
        let dir = folder("stop");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/slow", listener.local_addr().unwrap());
        let polls = Cell::new(0);
        let stop = || {
            polls.set(polls.get() + 1);
            polls.get() > 3
        };
        let error = download_until(&stop, &url, "", &dir.join("file"), &|_, _| {}).unwrap_err();
        assert_eq!(error, "stopped");
        assert!(is_empty(&dir));
        fs::remove_dir_all(dir).unwrap();
    }

    fn zip_with(path: &Path, entries: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (name, body) in entries {
            let options = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
            zip.start_file(*name, options).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    fn tar_with(path: &Path, name: &str) {
        let gzip = flate2::write::GzEncoder::new(
            fs::File::create(path).unwrap(),
            flate2::Compression::fast(),
        );
        let mut tar = tar::Builder::new(gzip);
        let mut header = tar::Header::new_gnu();
        header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
        header.set_size(2);
        header.set_mode(0o755);
        header.set_cksum();
        tar.append(&header, &b"hi"[..]).unwrap();
        tar.into_inner().unwrap().finish().unwrap();
    }

    #[test]
    fn a_single_top_folder_is_dropped() {
        let dir = folder("extract");
        zip_with(
            &dir.join("a.zip"),
            &[("gradle-9/bin/gradle", "hi"), ("gradle-9/LICENSE", "x")],
        );
        tar_with(&dir.join("a.tar.gz"), "jdk-21/bin/java");
        extract(&dir.join("a.zip"), &dir.join("tools/gradle")).unwrap();
        extract(&dir.join("a.tar.gz"), &dir.join("tools/jdk")).unwrap();
        let tools = dir.join("tools");
        for file in ["gradle/bin/gradle", "jdk/bin/java"] {
            assert_eq!(fs::read(tools.join(file)).unwrap(), b"hi");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = fs::metadata(tools.join(file)).unwrap().permissions().mode();
                assert_eq!(mode & 0o111, 0o111);
            }
        }
        assert_eq!(fs::read_dir(&tools).unwrap().count(), 2);
        // An archive with loose files keeps its layout, and replaces what was there.
        zip_with(&dir.join("b.zip"), &[("ubi", "new"), ("LICENSES.txt", "x")]);
        extract(&dir.join("b.zip"), &dir.join("tools/gradle")).unwrap();
        assert_eq!(fs::read(tools.join("gradle/ubi")).unwrap(), b"new");
        assert!(!tools.join("gradle/bin").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn archives_cannot_write_outside_their_folder() {
        let dir = folder("escape");
        zip_with(&dir.join("a.zip"), &[("../x", "hi")]);
        tar_with(&dir.join("a.tar.gz"), "../x");
        for archive in ["a.zip", "a.tar.gz"] {
            assert!(
                extract(&dir.join(archive), &dir.join("in/out")).is_err(),
                "{archive}"
            );
            assert!(!dir.join("x").exists() && !dir.join("in/x").exists());
            assert!(!dir.join("in/out").exists());
        }
        fs::remove_dir_all(dir).unwrap();
    }
}

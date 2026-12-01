//! Extraction for zip / tar.gz / tar.xz with path-traversal ("zip-slip")
//! protection.
//!
//! Protection model (defence in depth):
//! 1. Every entry name is resolved into a **relative** path component-wise:
//!    absolute paths, `..` components, Windows drive-letter prefixes and
//!    backslash separators are rejected outright — the resulting path is
//!    built only from vetted components, so `dest.join(rel)` can never
//!    escape `dest`.
//! 2. Symlinks and hardlinks are validated: an *absolute* target, or one
//!    that resolves outside the extraction root, is rejected. Internal links
//!    (`lib/libmysqlclient.so -> libmysqlclient.so.21`) are legitimate in
//!    runtime distributions and are created as-is.
//! 3. Only regular files, directories and internal links are accepted;
//!    anything else (devices, fifos, …) is an explicit error.
//!
//! `strip_components` drops the requested number of *real* components after
//! validation; an entry with too few components is an error, not a skip.

use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use langowanserver_core::catalog::ArchiveKind;

use crate::error::{DownloaderError, Result};

/// Extract `archive` into `dest` (created if missing), applying
/// `strip_components`. Returns the number of files written.
pub fn extract(
    archive: &Path,
    kind: ArchiveKind,
    dest: &Path,
    strip_components: u32,
) -> Result<u64> {
    fs::create_dir_all(dest).map_err(|source| DownloaderError::Io {
        path: dest.display().to_string(),
        source,
    })?;
    match kind {
        ArchiveKind::Zip => extract_zip(archive, dest, strip_components),
        ArchiveKind::TarGz => extract_tar(
            Box::new(flate2::read::GzDecoder::new(
                fs::File::open(archive).map_err(|source| DownloaderError::ArchiveIo {
                    path: archive.display().to_string(),
                    source,
                })?,
            )),
            dest,
            strip_components,
        ),
        ArchiveKind::TarXz => {
            // lzma-rs decodes the whole stream into memory (documented
            // limitation, tech_debt #18): xz buffers up to the uncompressed
            // size. Fine for dev-tool archive sizes; the biggest pinned
            // tar.xz (MySQL minimal) decompresses to ~0.5 GiB.
            let raw = fs::File::open(archive).map_err(|source| DownloaderError::ArchiveIo {
                path: archive.display().to_string(),
                source,
            })?;
            let mut plain = Vec::new();
            lzma_rs::xz_decompress(&mut std::io::BufReader::new(raw), &mut plain).map_err(
                |source| DownloaderError::ArchiveIo {
                    path: archive.display().to_string(),
                    source: std::io::Error::other(source.to_string()),
                },
            )?;
            extract_tar(
                Box::new(std::io::Cursor::new(plain)),
                dest,
                strip_components,
            )
        }
        ArchiveKind::TarBz2 => Err(DownloaderError::UnsupportedArchive {
            kind: "tar-bz2".to_string(),
        }),
    }
}

/// Turn an entry name into a vetted relative path, or fail loudly.
fn safe_relative_path(entry: &str, strip: u32) -> Result<PathBuf> {
    if entry.contains('\\') {
        // Backslashes are not path separators in archive member names on
        // unix and would let Windows builds interpret the name differently —
        // reject instead of guessing.
        return Err(DownloaderError::PathTraversal {
            entry: entry.to_string(),
        });
    }
    let path = Path::new(entry);
    if path.is_absolute() {
        return Err(DownloaderError::PathTraversal {
            entry: entry.to_string(),
        });
    }
    let mut components = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Normal(part) => {
                let part = part.to_string_lossy();
                // Windows drive-letter style prefixes ("C:") are meaningless
                // in an archive member name and dangerous on Windows hosts.
                if part.len() >= 2 && part.as_bytes()[1] == b':' {
                    return Err(DownloaderError::PathTraversal {
                        entry: entry.to_string(),
                    });
                }
                components.push(part.into_owned());
            }
            Component::CurDir => {}
            Component::ParentDir => {
                return Err(DownloaderError::PathTraversal {
                    entry: entry.to_string(),
                })
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(DownloaderError::PathTraversal {
                    entry: entry.to_string(),
                })
            }
        }
    }
    if components.is_empty() {
        return Err(DownloaderError::PathTraversal {
            entry: entry.to_string(),
        });
    }
    if strip > 0 {
        if (components.len() as u64) <= strip as u64 {
            return Err(DownloaderError::StripTooDeep {
                entry: entry.to_string(),
                strip,
            });
        }
        components.drain(..strip as usize);
    }
    let mut out = PathBuf::new();
    for part in components {
        out.push(part);
    }
    Ok(out)
}

fn write_file_regular(
    dest_root: &Path,
    rel: &Path,
    mut reader: impl Read,
    mode: Option<u32>,
) -> Result<()> {
    let full = dest_root.join(rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).map_err(|source| DownloaderError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }
    let mut out = fs::File::create(&full).map_err(|source| DownloaderError::Io {
        path: full.display().to_string(),
        source,
    })?;
    std::io::copy(&mut reader, &mut out).map_err(|source| DownloaderError::Io {
        path: full.display().to_string(),
        source,
    })?;
    #[cfg(unix)]
    if let Some(mode) = mode {
        let masked = mode & 0o777;
        if masked != 0 {
            std::fs::set_permissions(&full, std::os::unix::fs::PermissionsExt::from_mode(masked))
                .map_err(|source| DownloaderError::Io {
                path: full.display().to_string(),
                source,
            })?;
        }
    }
    #[cfg(windows)]
    let _ = mode; // zip unix modes have no meaning on NTFS ACLs
    Ok(())
}

fn extract_zip(archive: &Path, dest: &Path, strip: u32) -> Result<u64> {
    let file = fs::File::open(archive).map_err(|source| DownloaderError::ArchiveIo {
        path: archive.display().to_string(),
        source,
    })?;
    let mut zip = zip::ZipArchive::new(file).map_err(|source| DownloaderError::ArchiveIo {
        path: archive.display().to_string(),
        source: std::io::Error::other(source.to_string()),
    })?;
    let mut written = 0u64;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|source| DownloaderError::ArchiveIo {
                path: archive.display().to_string(),
                source: std::io::Error::other(source.to_string()),
            })?;
        let name = entry.name().to_string();
        if entry.is_dir() {
            let rel = safe_relative_path(&name, strip)?;
            let target = dest.join(&rel);
            fs::create_dir_all(&target).map_err(|source| DownloaderError::Io {
                path: target.display().to_string(),
                source,
            })?;
            continue;
        }
        if entry.is_symlink() {
            let rel = safe_relative_path(&name, strip)?;
            let mut target = String::new();
            entry
                .read_to_string(&mut target)
                .map_err(|source| DownloaderError::ArchiveIo {
                    path: archive.display().to_string(),
                    source,
                })?;
            create_link(dest, &rel, target.trim(), "symlink")?;
            written += 1;
            continue;
        }
        let rel = safe_relative_path(&name, strip)?;
        let mode = entry.unix_mode();
        write_file_regular(dest, &rel, &mut entry, mode)?;
        written += 1;
    }
    Ok(written)
}

/// Validate that a link target (symlink or hardlink) stays inside the
/// extraction root; returns the resolved target path (inside `dest`).
///
/// Security model (refined after the real-world MySQL smoke test): runtime
/// distributions legitimately use *internal* links
/// (`lib/libmysqlclient.so -> libmysqlclient.so.21`), so links are no longer
/// rejected wholesale. A link is rejected when it is absolute or resolves
/// outside `dest` — the actual zip-slip vector. On Windows, creating
/// symlinks needs OS privileges; a failure surfaces as an explicit I/O
/// error rather than silent dereferencing.
fn validate_link_target(dest: &Path, rel: &Path, linkname: &str, kind: &str) -> Result<PathBuf> {
    if linkname.starts_with('/') || linkname.starts_with('\\') {
        return Err(DownloaderError::LinkEntry {
            entry: rel.display().to_string(),
            entry_kind: format!("{kind} with absolute target `{linkname}`"),
        });
    }
    // Resolve the link destination relative to the link's own directory and
    // verify every component stays under `dest`.
    let base = dest.join(rel).parent().unwrap_or(dest).to_path_buf();
    let mut resolved = base.clone();
    let mut depth_ok = true;
    for comp in Path::new(linkname).components() {
        match comp {
            Component::Normal(part) => resolved.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
                if !resolved.starts_with(dest) {
                    depth_ok = false;
                    break;
                }
            }
            _ => {
                depth_ok = false;
                break;
            }
        }
    }
    if !depth_ok || !resolved.starts_with(dest) {
        return Err(DownloaderError::LinkEntry {
            entry: rel.display().to_string(),
            entry_kind: format!("{kind} escaping the install directory (`{linkname}`)"),
        });
    }
    Ok(resolved)
}

fn create_link(dest: &Path, rel: &Path, linkname: &str, kind: &str) -> Result<()> {
    validate_link_target(dest, rel, linkname, kind)?;
    let link_path = dest.join(rel);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(linkname, &link_path).map_err(|source| DownloaderError::Io {
            path: link_path.display().to_string(),
            source,
        })?;
    }
    #[cfg(windows)]
    {
        // Distinguish file/dir targets: best effort, honest failure.
        let target_path = dest.join(rel).parent().unwrap_or(dest).join(linkname);
        let created = if target_path.is_dir() {
            std::os::windows::fs::symlink_dir(linkname, &link_path)
        } else {
            std::os::windows::fs::symlink_file(linkname, &link_path)
        };
        created.map_err(|source| DownloaderError::Io {
            path: link_path.display().to_string(),
            source,
        })?;
    }
    Ok(())
}

fn extract_tar(reader: Box<dyn Read>, dest: &Path, strip: u32) -> Result<u64> {
    let mut archive = tar::Archive::new(reader);
    let entries = archive
        .entries()
        .map_err(|source| DownloaderError::ArchiveIo {
            path: "<tar stream>".to_string(),
            source,
        })?;
    let mut written = 0u64;
    for entry in entries {
        let mut entry = entry.map_err(|source| DownloaderError::ArchiveIo {
            path: "<tar stream>".to_string(),
            source,
        })?;
        let name = entry
            .path()
            .map_err(|source| DownloaderError::ArchiveIo {
                path: "<tar stream>".to_string(),
                source,
            })?
            .to_string_lossy()
            .into_owned();
        use tar::EntryType::*;
        match entry.header().entry_type() {
            Directory => {
                let rel = safe_relative_path(&name, strip)?;
                let target = dest.join(&rel);
                fs::create_dir_all(&target).map_err(|source| DownloaderError::Io {
                    path: target.display().to_string(),
                    source,
                })?;
            }
            Regular => {
                let rel = safe_relative_path(&name, strip)?;
                let mode = entry.header().mode().ok();
                write_file_regular(dest, &rel, &mut entry, mode)?;
                written += 1;
            }
            Symlink => {
                let linkname = entry
                    .header()
                    .link_name()
                    .map_err(|source| DownloaderError::ArchiveIo {
                        path: "<tar stream>".to_string(),
                        source,
                    })?
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let rel = safe_relative_path(&name, strip)?;
                create_link(dest, &rel, &linkname, "symlink")?;
                written += 1;
            }
            Link => {
                let linkname = entry
                    .header()
                    .link_name()
                    .map_err(|source| DownloaderError::ArchiveIo {
                        path: "<tar stream>".to_string(),
                        source,
                    })?
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let rel = safe_relative_path(&name, strip)?;
                let resolved = validate_link_target(dest, &rel, &linkname, "hardlink")?;
                let link_path = dest.join(&rel);
                fs::hard_link(&resolved, &link_path).map_err(|source| DownloaderError::Io {
                    path: link_path.display().to_string(),
                    source,
                })?;
                written += 1;
            }
            other => {
                return Err(DownloaderError::UnsupportedEntry {
                    entry: name,
                    ty: format!("{other:?}"),
                })
            }
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_zip(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opts: zip::write::SimpleFileOptions = Default::default();
            for (name, content) in entries {
                w.start_file(*name, opts).unwrap();
                std::io::Write::write_all(&mut w, content.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn zip_ok_entries_extract() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("ok.zip");
        let bytes = build_zip(&[("top/hello.txt", "hi"), ("top/bin/tool", "#!/bin/sh")]);
        std::fs::write(&zip_path, &bytes).unwrap();
        let out = tempfile::tempdir().unwrap();
        let n = extract(&zip_path, ArchiveKind::Zip, out.path(), 1).unwrap();
        assert_eq!(n, 2);
        assert_eq!(
            std::fs::read_to_string(out.path().join("hello.txt")).unwrap(),
            "hi"
        );
    }

    #[test]
    fn zip_slip_parent_components_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("evil.zip");
        let bytes = build_zip(&[("../../escaped.txt", "nope")]);
        std::fs::write(&zip_path, &bytes).unwrap();
        let out = tempfile::tempdir().unwrap();
        let err = extract(&zip_path, ArchiveKind::Zip, out.path(), 0).unwrap_err();
        assert!(
            matches!(err, DownloaderError::PathTraversal { .. }),
            "{err}"
        );
        assert!(
            !out.path().parent().unwrap().join("escaped.txt").exists(),
            "nothing may escape the destination"
        );
    }

    #[cfg(unix)]
    #[test]
    fn internal_symlinks_survive_but_escaping_ones_do_not() {
        // The MySQL layout case: lib/libmysqlclient.so -> libmysqlclient.so.21
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("links.tar.gz");
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(6);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(
                &mut header,
                "pkg/lib/lib.so.1",
                std::io::Cursor::new(b"libbin"),
            )
            .unwrap();
        // Build the link entries explicitly (append_link rewrites the header
        // after any pre-set checksum, which corrupts it).
        let link_header = |path: &str, target: &str| -> tar::Header {
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(tar::EntryType::Symlink);
            h.set_mode(0o777);
            h.set_size(0);
            h.set_path(std::path::Path::new(path)).unwrap();
            h.set_link_name(std::path::Path::new(target)).unwrap();
            h.set_cksum();
            h
        };
        let internal = link_header("pkg/lib/lib.so", "lib.so.1");
        builder.append(&internal, std::io::empty()).unwrap();
        let escaping = link_header("pkg/evil", "../outside");
        builder.append(&escaping, std::io::empty()).unwrap();
        // Compress into a FRESH Vec: GzEncoder appends to its inner writer,
        // so wrapping the tar Vec itself would keep raw tar bytes in front.
        let tar_bytes = builder.into_inner().unwrap();
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut enc, &tar_bytes).unwrap();
        let gz = enc.finish().unwrap();
        std::fs::write(&path, &gz).unwrap();

        let out = tempfile::tempdir().unwrap();
        let err = extract(&path, ArchiveKind::TarGz, out.path(), 1).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("escaping the install directory"),
            "the escaping link must be named: {msg}"
        );
        // The internal link was created before the error: it stays inside.
        let link_path = out.path().join("lib/lib.so");
        assert!(
            std::fs::symlink_metadata(&link_path)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false),
            "internal symlink must exist"
        );
        assert_eq!(
            std::fs::read_link(&link_path).unwrap(),
            std::path::PathBuf::from("lib.so.1")
        );
        assert!(
            !out.path().parent().unwrap().join("outside").exists(),
            "nothing may escape via a link"
        );
    }

    #[test]
    fn zip_absolute_path_and_backslash_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("evil2.zip");
        let bytes = build_zip(&[("/abs/evil.txt", "nope")]);
        std::fs::write(&zip_path, &bytes).unwrap();
        let out = tempfile::tempdir().unwrap();
        assert!(matches!(
            extract(&zip_path, ArchiveKind::Zip, out.path(), 0),
            Err(DownloaderError::PathTraversal { .. })
        ));
        let bytes = build_zip(&[("a\\..\\..\\evil.txt", "nope")]);
        std::fs::write(&zip_path, &bytes).unwrap();
        assert!(matches!(
            extract(&zip_path, ArchiveKind::Zip, out.path(), 0),
            Err(DownloaderError::PathTraversal { .. })
        ));
    }

    #[test]
    fn tar_gz_slip_and_symlink_rejected() {
        // The tar crate refuses to *write* `..` entries (its own safety),
        // so the traversal fixture is the committed malicious archive from
        // testdata/ (crafted with the stdlib tarfile module, see
        // testdata/craft_fixtures.py in the repo).
        let evil =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/tarslip-evil.tar.gz");
        let out = tempfile::tempdir().unwrap();
        let err = extract(&evil, ArchiveKind::TarGz, out.path(), 0).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("symlink") || msg.contains("escape the install directory"),
            "tar slip must be called out: {msg}"
        );
        // The committed archive's traversal entry must not have landed
        // anywhere outside the destination.
        assert!(!out
            .path()
            .parent()
            .unwrap()
            .join("escaped-traversal.txt")
            .exists());
    }

    #[test]
    fn tar_xz_roundtrip_and_strip_too_deep() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ok.tar.xz");
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size("payload".len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(
                &mut header,
                "pkg/data.txt",
                std::io::Cursor::new("payload".as_bytes()),
            )
            .unwrap();
        let plain = builder.into_inner().unwrap();
        let mut xz = Vec::new();
        lzma_rs::xz_compress(&mut std::io::Cursor::new(plain), &mut xz).unwrap();
        std::fs::write(&path, xz).unwrap();
        let out = tempfile::tempdir().unwrap();
        let n = extract(&path, ArchiveKind::TarXz, out.path(), 1).unwrap();
        assert_eq!(n, 1);
        assert_eq!(
            std::fs::read_to_string(out.path().join("data.txt")).unwrap(),
            "payload"
        );

        // strip_components deeper than the entry layout must fail loudly.
        let out2 = tempfile::tempdir().unwrap();
        let err = extract(&path, ArchiveKind::TarXz, out2.path(), 5).unwrap_err();
        assert!(matches!(err, DownloaderError::StripTooDeep { .. }));
    }
}

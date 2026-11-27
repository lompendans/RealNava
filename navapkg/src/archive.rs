//! The `.nava` package format: a gzip'd tar containing
//!   .NAVA/manifest.toml
//!   root/...            files, laid out relative to `/`

use anyhow::{bail, Context, Result};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::ctx::Ctx;
use crate::model::{Index, IndexEntry, Manifest};

pub fn sha256_file(p: &Path) -> Result<String> {
    let mut f = File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// `navapkg build <dir>`: dir holds manifest.toml and root/.
pub fn build(src: &Path, out_dir: &Path) -> Result<PathBuf> {
    let manifest_text = fs::read_to_string(src.join("manifest.toml"))
        .with_context(|| format!("{}/manifest.toml missing", src.display()))?;
    let m: Manifest = toml::from_str(&manifest_text).context("parsing manifest.toml")?;
    let root = src.join("root");
    if !root.is_dir() {
        bail!("{}/root/ missing", src.display());
    }
    fs::create_dir_all(out_dir)?;
    let out = out_dir.join(format!("{}-{}.nava", m.name, m.version));
    let gz = GzEncoder::new(File::create(&out)?, Compression::best());
    let mut tar = tar::Builder::new(gz);
    tar.follow_symlinks(false);

    let mut hdr = tar::Header::new_gnu();
    hdr.set_size(manifest_text.len() as u64);
    hdr.set_mode(0o644);
    hdr.set_mtime(0);
    hdr.set_cksum();
    tar.append_data(&mut hdr, ".NAVA/manifest.toml", manifest_text.as_bytes())?;

    let mut entries: Vec<_> = walkdir::WalkDir::new(&root)
        .min_depth(1)
        .sort_by_file_name()
        .into_iter()
        .collect::<Result<_, _>>()?;
    entries.sort_by(|a, b| a.path().cmp(b.path()));
    for e in entries {
        let rel = e.path().strip_prefix(src)?;
        tar.append_path_with_name(e.path(), rel)?;
    }
    tar.into_inner()?.finish()?.flush()?;
    Ok(out)
}

pub fn read_manifest(pkg: &Path) -> Result<Manifest> {
    let mut ar = tar::Archive::new(GzDecoder::new(File::open(pkg)?));
    for e in ar.entries()? {
        let mut e = e?;
        if e.path()?.as_ref() == Path::new(".NAVA/manifest.toml") {
            let mut s = String::new();
            e.read_to_string(&mut s)?;
            return Ok(toml::from_str(&s)?);
        }
    }
    bail!("{} has no .NAVA/manifest.toml", pkg.display())
}

/// `navapkg index <dir>`: write <dir>/index.toml for every .nava in it.
pub fn index(dir: &Path) -> Result<usize> {
    let mut idx = Index::default();
    let mut files: Vec<_> = fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("nava"))
        .collect();
    files.sort();
    for p in files {
        let m = read_manifest(&p)?;
        idx.packages.push(IndexEntry {
            name: m.name,
            version: m.version,
            description: m.description,
            file: p.file_name().unwrap().to_string_lossy().into(),
            sha256: sha256_file(&p)?,
            size: fs::metadata(&p)?.len(),
            depends: m.depends,
            deb_depends: m.deb_depends,
            repo: String::new(),
            repo_url: String::new(),
        });
    }
    let n = idx.packages.len();
    fs::write(dir.join("index.toml"), toml::to_string_pretty(&idx)?)?;
    Ok(n)
}

/// Unpack `root/` of a package. Returns every path written (files, symlinks),
/// rolling back on failure. `owners` maps already-owned paths to packages.
pub fn extract(
    ctx: &Ctx,
    pkg_file: &Path,
    pkg_name: &str,
    owners: &BTreeMap<String, String>,
    force: bool,
) -> Result<Vec<String>> {
    let mut written: Vec<PathBuf> = Vec::new();
    let res = (|| -> Result<()> {
        let prefix = ctx.prefix();
        let mut ar = tar::Archive::new(GzDecoder::new(File::open(pkg_file)?));
        ar.set_preserve_permissions(true);
        for e in ar.entries()? {
            let mut e = e?;
            let path = e.path()?.into_owned();
            let Ok(rel) = path.strip_prefix("root") else { continue };
            if rel.as_os_str().is_empty() {
                continue;
            }
            let target = ctx.target_for(rel)?;
            ensure_no_symlink_escape(&prefix, &target)?;
            let et = e.header().entry_type();
            if et.is_dir() {
                fs::create_dir_all(&target)?;
                continue;
            }
            if !(et.is_file() || et.is_symlink()) {
                bail!("unsupported entry type in package: {}", rel.display());
            }
            let key = target.to_string_lossy().to_string();
            if let Some(owner) = owners.get(&key) {
                if owner != pkg_name && !force {
                    bail!("{key} is owned by {owner}");
                }
            } else if target.symlink_metadata().is_ok() && !force {
                bail!("{key} already exists (use --force to overwrite)");
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            if target.symlink_metadata().is_ok() {
                fs::remove_file(&target)?;
            }
            e.unpack(&target)
                .with_context(|| format!("writing {}", target.display()))?;
            written.push(target);
        }
        Ok(())
    })();
    if let Err(err) = res {
        for p in written.iter().rev() {
            let _ = fs::remove_file(p);
        }
        return Err(err);
    }
    Ok(written.into_iter().map(|p| p.to_string_lossy().into()).collect())
}

/// Refuse to write through a symlinked parent directory that leaves `prefix`.
fn ensure_no_symlink_escape(prefix: &Path, target: &Path) -> Result<()> {
    let mut cur = target.parent();
    while let Some(dir) = cur {
        if dir == prefix || !dir.starts_with(prefix) {
            break;
        }
        if let Ok(md) = dir.symlink_metadata() {
            if md.file_type().is_symlink() {
                let real = fs::canonicalize(dir)?;
                let real_prefix = fs::canonicalize(prefix).unwrap_or(prefix.to_path_buf());
                if !real.starts_with(&real_prefix) {
                    bail!("refusing to write through symlink {}", dir.display());
                }
            }
        }
        cur = dir.parent();
    }
    Ok(())
}

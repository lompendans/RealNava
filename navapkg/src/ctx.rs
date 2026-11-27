//! Where navapkg reads config and writes state.
//!
//! * System mode (running as root, or `--root DIR`): packages install under the
//!   root, state lives in `<root>/var/lib/navapkg`.
//! * User mode (a normal user, no `--root`): packages install into `~/.local`
//!   (`usr/bin/x` -> `~/.local/bin/x`), so `navapkg install editor` works
//!   without sudo, as long as the package only ships files under `usr/`.

use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::model::{Config, Index, IndexEntry, Installed};

pub enum Mode {
    System { root: PathBuf },
    User { home: PathBuf },
}

pub struct Ctx {
    pub mode: Mode,
    pub config_path: PathBuf,
    pub cache_dir: PathBuf,
    pub db_dir: PathBuf,
}

pub fn is_root_user() -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        fs::metadata("/proc/self").map(|m| m.uid() == 0).unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        false
    }
}

impl Ctx {
    pub fn new(root: Option<PathBuf>, user: bool) -> Result<Self> {
        let sys_root = root.clone().unwrap_or_else(|| PathBuf::from("/"));
        let config_path = std::env::var_os("NAVAPKG_CONFIG")
            .map(PathBuf::from)
            .unwrap_or_else(|| sys_root.join("etc/navapkg/repos.toml"));

        if root.is_none() && (user || !is_root_user()) {
            let home = PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?);
            let data = std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".local/share"));
            let cache = std::env::var_os("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".cache"));
            return Ok(Ctx {
                mode: Mode::User { home },
                config_path,
                cache_dir: cache.join("navapkg"),
                db_dir: data.join("navapkg/installed"),
            });
        }
        Ok(Ctx {
            config_path,
            cache_dir: sys_root.join("var/cache/navapkg"),
            db_dir: sys_root.join("var/lib/navapkg/installed"),
            mode: Mode::System { root: sys_root },
        })
    }

    pub fn is_user(&self) -> bool {
        matches!(self.mode, Mode::User { .. })
    }

    pub fn is_live_system(&self) -> bool {
        matches!(&self.mode, Mode::System { root } if root == Path::new("/"))
    }

    /// Map a path inside a package's `root/` to where it goes on disk.
    pub fn target_for(&self, rel: &Path) -> Result<PathBuf> {
        for c in rel.components() {
            match c {
                Component::Normal(_) => {}
                _ => bail!("unsafe path in package: {}", rel.display()),
            }
        }
        match &self.mode {
            Mode::System { root } => Ok(root.join(rel)),
            Mode::User { home } => match rel.strip_prefix("usr") {
                Ok(rest) => Ok(home.join(".local").join(rest)),
                Err(_) => bail!(
                    "this package writes {} — install it system-wide with sudo",
                    Path::new("/").join(rel).display()
                ),
            },
        }
    }

    /// The prefix every target path must stay under (symlink-escape check).
    pub fn prefix(&self) -> PathBuf {
        match &self.mode {
            Mode::System { root } => root.clone(),
            Mode::User { home } => home.join(".local"),
        }
    }

    pub fn config(&self) -> Result<Config> {
        let text = fs::read_to_string(&self.config_path).with_context(|| {
            format!("no repositories configured ({} missing)", self.config_path.display())
        })?;
        Ok(toml::from_str(&text).with_context(|| format!("parsing {}", self.config_path.display()))?)
    }

    pub fn index_path(&self, repo: &str) -> PathBuf {
        self.cache_dir.join("indexes").join(format!("{repo}.toml"))
    }

    /// All packages from every synced repo; first repo wins on name clashes,
    /// otherwise the highest version.
    pub fn available(&self) -> Result<BTreeMap<String, IndexEntry>> {
        let cfg = self.config()?;
        let mut out: BTreeMap<String, IndexEntry> = BTreeMap::new();
        for repo in &cfg.repos {
            let p = self.index_path(&repo.name);
            let Ok(text) = fs::read_to_string(&p) else { continue };
            let idx: Index = toml::from_str(&text).with_context(|| format!("parsing {}", p.display()))?;
            for mut e in idx.packages {
                e.repo = repo.name.clone();
                e.repo_url = repo.url.clone();
                match out.get(&e.name) {
                    Some(prev)
                        if crate::model::cmp_version(&prev.version, &e.version)
                            != std::cmp::Ordering::Less => {}
                    _ => {
                        out.insert(e.name.clone(), e);
                    }
                }
            }
        }
        Ok(out)
    }

    pub fn has_indexes(&self) -> bool {
        self.config()
            .map(|c| c.repos.iter().any(|r| self.index_path(&r.name).exists()))
            .unwrap_or(false)
    }

    pub fn installed(&self) -> Result<BTreeMap<String, Installed>> {
        let mut out = BTreeMap::new();
        let Ok(rd) = fs::read_dir(&self.db_dir) else { return Ok(out) };
        for ent in rd {
            let p = ent?.path();
            if p.extension().and_then(|s| s.to_str()) != Some("toml") {
                continue;
            }
            let rec: Installed = toml::from_str(&fs::read_to_string(&p)?)
                .with_context(|| format!("parsing {}", p.display()))?;
            out.insert(rec.name.clone(), rec);
        }
        Ok(out)
    }

    pub fn save_installed(&self, rec: &Installed) -> Result<()> {
        fs::create_dir_all(&self.db_dir)?;
        let p = self.db_dir.join(format!("{}.toml", rec.name));
        let tmp = p.with_extension("toml.tmp");
        fs::write(&tmp, toml::to_string_pretty(rec)?)?;
        fs::rename(tmp, p)?;
        Ok(())
    }

    pub fn forget_installed(&self, name: &str) -> Result<()> {
        let p = self.db_dir.join(format!("{name}.toml"));
        if p.exists() {
            fs::remove_file(p)?;
        }
        Ok(())
    }
}

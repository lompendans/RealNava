use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// `.NAVA/manifest.toml` inside every package, and `manifest.toml` in a package source dir.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    /// Other Nava packages this one needs.
    #[serde(default)]
    pub depends: Vec<String>,
    /// Debian packages this one needs (installed through apt).
    #[serde(default)]
    pub deb_depends: Vec<String>,
}

/// One entry of a repository's `index.toml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexEntry {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub file: String,
    pub sha256: String,
    pub size: u64,
    #[serde(default)]
    pub depends: Vec<String>,
    #[serde(default)]
    pub deb_depends: Vec<String>,
    /// Filled in at load time, not stored.
    #[serde(skip)]
    pub repo: String,
    #[serde(skip)]
    pub repo_url: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Index {
    #[serde(default, rename = "package")]
    pub packages: Vec<IndexEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repo {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default, rename = "repo")]
    pub repos: Vec<Repo>,
}

/// Record of an installed package: `<db>/<name>.toml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Installed {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub repo: String,
    #[serde(default)]
    pub depends: Vec<String>,
    /// Absolute paths written by this package.
    pub files: Vec<String>,
}

/// Compare dotted versions numerically where possible: 2.10.0 > 2.9.3.
pub fn cmp_version(a: &str, b: &str) -> Ordering {
    let pa: Vec<&str> = a.split(['.', '-', '+']).collect();
    let pb: Vec<&str> = b.split(['.', '-', '+']).collect();
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).copied().unwrap_or("0");
        let y = pb.get(i).copied().unwrap_or("0");
        let o = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(m), Ok(n)) => m.cmp(&n),
            _ => x.cmp(y),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert_eq!(cmp_version("2.10.0", "2.9.3"), Ordering::Greater);
        assert_eq!(cmp_version("1.0", "1.0.0"), Ordering::Equal);
        assert_eq!(cmp_version("1.0.1", "1.0.2"), Ordering::Less);
    }
}

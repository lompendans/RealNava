//! navapkg — the Nava OS package manager.
//!
//!   navapkg install editor
//!   fetching  editor 2.4.1  ██████████████████████ 100%
//!   ✓ installed in 1.2 s

mod archive;
mod ctx;
mod model;
mod ui;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use ctx::Ctx;
use model::{cmp_version, IndexEntry, Installed};
use ui::Style;

#[derive(Parser)]
#[command(name = "navapkg", version, about = "Own packages. One command.")]
struct Cli {
    /// Operate on another root filesystem (used when building images).
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    /// Install into ~/.local even when running as root.
    #[arg(long, global = true)]
    user: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Install packages (and their dependencies).
    #[command(alias = "i", alias = "add")]
    Install {
        #[arg(required = true)]
        packages: Vec<String>,
        /// Overwrite files not owned by any package.
        #[arg(long)]
        force: bool,
        /// Reinstall even if already installed.
        #[arg(long)]
        reinstall: bool,
    },
    /// Remove installed packages.
    #[command(alias = "rm", alias = "uninstall")]
    Remove {
        #[arg(required = true)]
        packages: Vec<String>,
    },
    /// Sync repository indexes.
    #[command(alias = "sync")]
    Update,
    /// Update indexes and upgrade every installed package.
    Upgrade,
    /// Search package names and descriptions.
    #[command(alias = "s")]
    Search { query: Vec<String> },
    /// Show details about a package.
    Info { package: String },
    /// List installed packages (or --available).
    #[command(alias = "ls")]
    List {
        #[arg(long)]
        available: bool,
    },
    /// List files owned by an installed package.
    Files { package: String },
    /// Build a .nava from a source dir containing manifest.toml and root/.
    Build {
        dir: PathBuf,
        #[arg(short, long, default_value = ".")]
        out: PathBuf,
    },
    /// Generate index.toml for a directory of .nava files.
    Index { dir: PathBuf },
}

fn main() {
    let cli = Cli::parse();
    let st = Style::detect();
    if let Err(e) = run(cli, &st) {
        eprintln!("{} {:#}", st.err("navapkg:"), e);
        std::process::exit(1);
    }
}

fn run(cli: Cli, st: &Style) -> Result<()> {
    match cli.cmd {
        Cmd::Build { dir, out } => {
            let p = archive::build(&dir, &out)?;
            st.success(&format!("built {}", p.display()));
            Ok(())
        }
        Cmd::Index { dir } => {
            let n = archive::index(&dir)?;
            st.success(&format!("indexed {n} packages in {}", dir.join("index.toml").display()));
            Ok(())
        }
        cmd => {
            let ctx = Ctx::new(cli.root, cli.user)?;
            match cmd {
                Cmd::Install { packages, force, reinstall } => install(&ctx, st, &packages, force, reinstall),
                Cmd::Remove { packages } => remove(&ctx, st, &packages),
                Cmd::Update => update(&ctx, st),
                Cmd::Upgrade => upgrade(&ctx, st),
                Cmd::Search { query } => search(&ctx, st, &query.join(" ")),
                Cmd::Info { package } => info(&ctx, st, &package),
                Cmd::List { available } => list(&ctx, st, available),
                Cmd::Files { package } => files(&ctx, &package),
                Cmd::Build { .. } | Cmd::Index { .. } => unreachable!(),
            }
        }
    }
}

// ---------------------------------------------------------------- fetching

/// Open a repo-relative URL as a reader plus its length.
fn open_url(url: &str) -> Result<(Box<dyn Read>, u64)> {
    if let Some(path) = url.strip_prefix("file://") {
        let f = File::open(path).with_context(|| format!("opening {path}"))?;
        let len = f.metadata()?.len();
        return Ok((Box::new(f), len));
    }
    if url.starts_with("https://") || url.starts_with("http://") {
        let resp = ureq::get(url)
            .set("User-Agent", concat!("navapkg/", env!("CARGO_PKG_VERSION")))
            .call()
            .with_context(|| format!("fetching {url}"))?;
        let len = resp
            .header("Content-Length")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        return Ok((Box::new(resp.into_reader()), len));
    }
    // Plain path.
    let f = File::open(url).with_context(|| format!("opening {url}"))?;
    let len = f.metadata()?.len();
    Ok((Box::new(f), len))
}

fn join_url(base: &str, file: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), file)
}

fn download(st: &Style, url: &str, dest: &Path, label: &str, expect_size: u64) -> Result<()> {
    let (mut r, len) = open_url(url)?;
    let total = if len > 0 { len } else { expect_size };
    if let Some(p) = dest.parent() {
        fs::create_dir_all(p)?;
    }
    let tmp = dest.with_extension("part");
    let mut f = File::create(&tmp)?;
    let mut buf = vec![0u8; 1 << 15];
    let mut done = 0u64;
    let mut last_draw = Instant::now();
    st.progress("fetching", label, 0, total);
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n])?;
        done += n as u64;
        if last_draw.elapsed().as_millis() > 30 {
            st.progress("fetching", label, done, total);
            last_draw = Instant::now();
        }
    }
    f.flush()?;
    st.progress("fetching", label, total.max(done), total.max(done));
    st.progress_end();
    fs::rename(tmp, dest)?;
    Ok(())
}

// ---------------------------------------------------------------- commands

fn update(ctx: &Ctx, st: &Style) -> Result<()> {
    let cfg = ctx.config()?;
    if cfg.repos.is_empty() {
        bail!("no repositories in {}", ctx.config_path.display());
    }
    for repo in &cfg.repos {
        let url = join_url(&repo.url, "index.toml");
        let (mut r, _) = open_url(&url)?;
        let mut text = String::new();
        r.read_to_string(&mut text)?;
        let idx: model::Index = toml::from_str(&text).with_context(|| format!("parsing {url}"))?;
        let p = ctx.index_path(&repo.name);
        fs::create_dir_all(p.parent().unwrap())?;
        fs::write(&p, &text)?;
        st.step("syncing", &format!("{}  {}", st.bold(&repo.name), st.dim(&format!("{} packages", idx.packages.len()))));
    }
    st.success("repositories up to date");
    Ok(())
}

fn ensure_indexes(ctx: &Ctx, st: &Style) -> Result<()> {
    if !ctx.has_indexes() {
        update(ctx, st)?;
    }
    Ok(())
}

/// Depth-first dependency resolution; result is in install order.
fn resolve(
    names: &[String],
    avail: &BTreeMap<String, IndexEntry>,
) -> Result<Vec<IndexEntry>> {
    fn visit(
        n: &str,
        avail: &BTreeMap<String, IndexEntry>,
        seen: &mut BTreeSet<String>,
        stack: &mut Vec<String>,
        out: &mut Vec<IndexEntry>,
    ) -> Result<()> {
        if seen.contains(n) {
            return Ok(());
        }
        if stack.iter().any(|s| s == n) {
            bail!("dependency cycle: {} -> {n}", stack.join(" -> "));
        }
        let e = avail.get(n).with_context(|| format!("no package named '{n}' (try: navapkg search {n})"))?;
        stack.push(n.to_string());
        for d in &e.depends {
            visit(d, avail, seen, stack, out)?;
        }
        stack.pop();
        seen.insert(n.to_string());
        out.push(e.clone());
        Ok(())
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for n in names {
        visit(n, avail, &mut seen, &mut Vec::new(), &mut out)?;
    }
    Ok(out)
}

fn deb_installed(pkg: &str, ctx: &Ctx) -> bool {
    let mut cmd = Command::new("dpkg-query");
    if let ctx::Mode::System { root } = &ctx.mode {
        if root != Path::new("/") {
            cmd.arg(format!("--admindir={}", root.join("var/lib/dpkg").display()));
        }
    }
    cmd.args(["-W", "-f=${Status}", pkg])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("install ok installed"))
        .unwrap_or(false)
}

fn ensure_deb_deps(ctx: &Ctx, st: &Style, plan: &[IndexEntry]) -> Result<()> {
    let mut missing: Vec<String> = plan
        .iter()
        .flat_map(|e| e.deb_depends.iter().cloned())
        .filter(|d| !deb_installed(d, ctx))
        .collect();
    missing.sort();
    missing.dedup();
    if missing.is_empty() {
        return Ok(());
    }
    if !ctx.is_live_system() || !ctx::is_root_user() {
        bail!(
            "needs Debian packages: {} — run: sudo navapkg install {}",
            missing.join(", "),
            plan.last().map(|e| e.name.as_str()).unwrap_or("")
        );
    }
    st.step("debian", &missing.join(" "));
    let status = Command::new("apt-get")
        .args(["install", "-y", "--no-install-recommends"])
        .args(&missing)
        .env("DEBIAN_FRONTEND", "noninteractive")
        .status()
        .context("running apt-get")?;
    if !status.success() {
        bail!("apt-get failed installing {}", missing.join(" "));
    }
    Ok(())
}

fn install(ctx: &Ctx, st: &Style, names: &[String], force: bool, reinstall: bool) -> Result<()> {
    let t0 = Instant::now();
    ensure_indexes(ctx, st)?;
    let avail = ctx.available()?;
    let installed = ctx.installed()?;

    let plan: Vec<IndexEntry> = resolve(names, &avail)?
        .into_iter()
        .filter(|e| {
            let explicit = names.contains(&e.name);
            match installed.get(&e.name) {
                None => true,
                Some(i) => {
                    cmp_version(&i.version, &e.version) == std::cmp::Ordering::Less
                        || (explicit && reinstall)
                }
            }
        })
        .collect();

    if plan.is_empty() {
        for n in names {
            if let Some(i) = installed.get(n) {
                st.success(&format!("{} {} is already installed", i.name, i.version));
            }
        }
        return Ok(());
    }

    ensure_deb_deps(ctx, st, &plan)?;

    // Paths currently owned by any package.
    let mut owners: BTreeMap<String, String> = BTreeMap::new();
    for (n, rec) in &installed {
        for f in &rec.files {
            owners.insert(f.clone(), n.clone());
        }
    }

    for e in &plan {
        let label = format!("{} {}", e.name, e.version);
        let cached = ctx.cache_dir.join("pkgs").join(&e.file);
        let fresh = cached.exists() && archive::sha256_file(&cached)? == e.sha256;
        if !fresh {
            download(st, &join_url(&e.repo_url, &e.file), &cached, &label, e.size)?;
        } else {
            st.progress("fetching", &label, e.size, e.size);
            st.progress_end();
        }
        let sum = archive::sha256_file(&cached)?;
        if sum != e.sha256 {
            let _ = fs::remove_file(&cached);
            bail!("checksum mismatch for {label}: expected {}, got {sum}", e.sha256);
        }

        let old = installed.get(&e.name);
        let files = archive::extract(ctx, &cached, &e.name, &owners, force)?;
        // Upgrade: drop files the new version no longer ships.
        if let Some(old) = old {
            let keep: BTreeSet<&String> = files.iter().collect();
            for f in &old.files {
                if !keep.contains(f) {
                    let _ = fs::remove_file(f);
                }
            }
        }
        for f in &files {
            owners.insert(f.clone(), e.name.clone());
        }
        ctx.save_installed(&Installed {
            name: e.name.clone(),
            version: e.version.clone(),
            description: e.description.clone(),
            repo: e.repo.clone(),
            depends: e.depends.clone(),
            files,
        })?;
    }
    refresh_desktop_caches(ctx);
    st.success(&format!("installed in {:.1} s", t0.elapsed().as_secs_f64()));
    Ok(())
}

fn refresh_desktop_caches(ctx: &Ctx) {
    let apps = match &ctx.mode {
        ctx::Mode::User { home } => home.join(".local/share/applications"),
        ctx::Mode::System { root } => root.join("usr/share/applications"),
    };
    if apps.is_dir() && (ctx.is_user() || ctx.is_live_system()) {
        let _ = Command::new("update-desktop-database").arg(&apps).output();
    }
}

fn remove(ctx: &Ctx, st: &Style, names: &[String]) -> Result<()> {
    let installed = ctx.installed()?;
    for n in names {
        if !installed.contains_key(n) {
            bail!("{n} is not installed");
        }
        let dependents: Vec<&String> = installed
            .values()
            .filter(|r| !names.contains(&r.name) && r.depends.contains(n))
            .map(|r| &r.name)
            .collect();
        if !dependents.is_empty() {
            bail!("{n} is needed by {}", dependents.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "));
        }
    }
    let prefix = ctx.prefix();
    for n in names {
        let rec = &installed[n];
        let mut dirs = BTreeSet::new();
        for f in &rec.files {
            let p = Path::new(f);
            if p.symlink_metadata().is_ok() {
                fs::remove_file(p).with_context(|| format!("removing {f}"))?;
            }
            let mut d = p.parent();
            while let Some(dir) = d {
                if dir == prefix || !dir.starts_with(&prefix) {
                    break;
                }
                dirs.insert(dir.to_path_buf());
                d = dir.parent();
            }
        }
        // Deepest first; only removes dirs that are now empty.
        for d in dirs.iter().rev() {
            let _ = fs::remove_dir(d);
        }
        ctx.forget_installed(n)?;
        st.success(&format!("removed {} {}", rec.name, rec.version));
    }
    refresh_desktop_caches(ctx);
    Ok(())
}

fn upgrade(ctx: &Ctx, st: &Style) -> Result<()> {
    update(ctx, st)?;
    let avail = ctx.available()?;
    let outdated: Vec<String> = ctx
        .installed()?
        .values()
        .filter(|i| {
            avail
                .get(&i.name)
                .map(|a| cmp_version(&i.version, &a.version) == std::cmp::Ordering::Less)
                .unwrap_or(false)
        })
        .map(|i| i.name.clone())
        .collect();
    if outdated.is_empty() {
        st.success("everything is up to date");
        return Ok(());
    }
    install(ctx, st, &outdated, false, false)
}

fn search(ctx: &Ctx, st: &Style, q: &str) -> Result<()> {
    ensure_indexes(ctx, st)?;
    let q = q.to_lowercase();
    let installed = ctx.installed()?;
    let mut any = false;
    for e in ctx.available()?.values() {
        if q.is_empty() || e.name.to_lowercase().contains(&q) || e.description.to_lowercase().contains(&q) {
            any = true;
            let mark = if installed.contains_key(&e.name) { st.ok(" installed") } else { String::new() };
            println!("{} {}{}", st.accent(&e.name), st.dim(&e.version), mark);
            if !e.description.is_empty() {
                println!("  {}", e.description);
            }
        }
    }
    if !any {
        println!("{}", st.dim("no packages found"));
    }
    Ok(())
}

fn info(ctx: &Ctx, st: &Style, name: &str) -> Result<()> {
    ensure_indexes(ctx, st)?;
    let avail = ctx.available()?;
    let installed = ctx.installed()?;
    let e = avail.get(name);
    let i = installed.get(name);
    if e.is_none() && i.is_none() {
        bail!("no package named '{name}'");
    }
    let row = |k: &str, v: &str| println!("{}  {}", st.dim(&format!("{k:<12}")), v);
    row("name", &st.bold(name));
    if let Some(e) = e {
        row("version", &e.version);
        row("description", &e.description);
        row("repository", &e.repo);
        row("size", &format!("{:.1} KiB", e.size as f64 / 1024.0));
        if !e.depends.is_empty() {
            row("depends", &e.depends.join(", "));
        }
        if !e.deb_depends.is_empty() {
            row("debian deps", &e.deb_depends.join(", "));
        }
    }
    match i {
        Some(i) => row("installed", &st.ok(&format!("{} ({} files)", i.version, i.files.len()))),
        None => row("installed", "no"),
    }
    Ok(())
}

fn list(ctx: &Ctx, st: &Style, available: bool) -> Result<()> {
    if available {
        ensure_indexes(ctx, st)?;
        for e in ctx.available()?.values() {
            println!("{:<24} {}", e.name, st.dim(&e.version));
        }
        return Ok(());
    }
    let inst = ctx.installed()?;
    if inst.is_empty() {
        println!("{}", st.dim("no packages installed"));
    }
    for i in inst.values() {
        println!("{:<24} {}", i.name, st.dim(&i.version));
    }
    Ok(())
}

fn files(ctx: &Ctx, name: &str) -> Result<()> {
    let inst = ctx.installed()?;
    let rec = inst.get(name).with_context(|| format!("{name} is not installed"))?;
    for f in &rec.files {
        println!("{f}");
    }
    Ok(())
}

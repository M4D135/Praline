// macOS only. Public, read-only release discovery. No account or cat data
// is sent to GitHub. All network and signature work stays off the frame loop.
use std::{
    fs,
    io::{self, Read},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread::{self, JoinHandle},
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const FEED: &str = "https://api.github.com/repos/M4D135/Praline/releases?per_page=30";
const LIB: &str = "libpraline_ferro.dylib";
const APP: &str = "Praline.app";
const EXE: &str = "Praline.app/Contents/MacOS/Praline";
const INFO: &str = "Praline.app/Contents/Info.plist";
const FILES: [&str; 7] = [
    EXE,
    INFO,
    "Praline.app/Contents/Resources/Praline.icns",
    "Praline.app/Contents/Resources/en.lproj/InfoPlist.strings",
    "Praline.app/Contents/Resources/fr.lproj/InfoPlist.strings",
    "Praline.app/Contents/_CodeSignature/CodeResources",
    LIB,
];
const LIMIT: u64 = 32 * 1024 * 1024;
type Result<T> = std::result::Result<T, &'static str>;
type Number = [u32; 3];
fn number(s: &str) -> Option<Number> {
    let mut parts = s.split('.');
    let mut n = [0; 3];
    for v in &mut n {
        let p = parts.next()?;
        *v = p.parse().ok()?;
        if v.to_string() != p {
            return None;
        }
    }
    parts.next().is_none().then_some(n)
}
fn package(v: &str) -> String {
    format!("Praline-{v}-macOS-arm64.zip")
}
#[derive(Clone, Debug)]
struct Release {
    version: String,
    local: Option<PathBuf>,
}
fn latest(json: &[u8], local: &Path, installed: &str) -> Result<Option<Release>> {
    let mut best = number(installed).ok_or("Version installée inconnue")?;
    let mut offer = None;
    if let Ok(files) = fs::read_dir(local) {
        for entry in files.flatten() {
            let name = entry.file_name();
            let Some(v) = name
                .to_str()
                .and_then(|s| s.strip_prefix("Praline-"))
                .and_then(|s| s.strip_suffix("-macOS-arm64.zip"))
            else {
                continue;
            };
            if let Some(n) = number(v).filter(|n| *n > best) {
                if !entry.file_type().is_ok_and(|f| f.is_file()) {
                    continue;
                }
                best = n;
                offer = Some(Release {
                    version: v.to_owned(),
                    local: Some(entry.path()),
                });
            }
        }
    }
    #[derive(serde::Deserialize)]
    struct Item {
        tag_name: String,
        prerelease: bool,
        draft: bool,
        assets: Vec<Asset>,
    }
    #[derive(serde::Deserialize)]
    struct Asset {
        name: String,
    }
    let Ok(items) = serde_json::from_slice::<Vec<Item>>(json) else {
        return offer
            .map(Some)
            .ok_or("GitHub indisponible. Réessayer plus tard.");
    };
    for r in items {
        if r.prerelease || r.draft {
            continue;
        }
        let Some(v) = r.tag_name.strip_prefix('v') else {
            continue;
        };
        if let Some(n) = number(v).filter(|n| *n > best) {
            if r.assets.iter().any(|a| a.name == package(v)) {
                best = n;
                offer = Some(Release {
                    version: v.to_owned(),
                    local: None,
                });
            }
        }
    }
    Ok(offer)
}
fn get(url: &str, limit: u64) -> Result<Vec<u8>> {
    let output = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--fail",
            "--silent",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "4",
            "--connect-timeout",
            "6",
            "--max-time",
            if limit == LIMIT { "100" } else { "14" },
            "--max-filesize",
            &limit.to_string(),
            "--user-agent",
            "Praline/macOS",
            url,
        ])
        .output()
        .map_err(|_| "Connexion impossible")?;
    if !output.status.success() || output.stdout.len() as u64 > limit {
        return Err("Téléchargement impossible");
    }
    Ok(output.stdout)
}
fn check() -> Result<Option<Release>> {
    let json = get(FEED, 2 * 1024 * 1024).unwrap_or_default();
    latest(&json, &crate::home().join("Mises à jour"), VERSION)
}

enum Response {
    Checked(Option<Release>),
    Verified(Stage),
}
#[derive(Default)]
pub struct Updates {
    pub message: String,
    offer: Option<Release>,
    task: Option<JoinHandle<Result<Response>>>,
}
impl Updates {
    pub fn available(&self) -> bool {
        self.offer.is_some()
    }
    pub fn button(&self) -> Option<&'static str> {
        if self.task.is_some() {
            None
        } else if self.available() {
            Some("Installer et relancer")
        } else {
            Some("Rechercher")
        }
    }
    pub fn start(&mut self) {
        if self.task.is_some() {
            return;
        }
        let install = self.offer.clone();
        self.message = if install.is_some() {
            "Préparation et vérification de la signature…"
        } else {
            "Recherche en cours…"
        }
        .into();
        self.task = Some(thread::spawn(move || match install {
            Some(r) => prepare(&r).map(Response::Verified),
            None => check().map(Response::Checked),
        }));
    }
    pub fn poll(&mut self) -> Option<Stage> {
        if !self.task.as_ref().is_some_and(|t| t.is_finished()) {
            return None;
        }
        let result = self
            .task
            .take()?
            .join()
            .unwrap_or(Err("Vérification interrompue"));
        match result {
            Ok(Response::Checked(Some(r))) => {
                self.message = match (crate::lang::english(), r.local.is_some()) {
                    (true, true) => format!("Version {} available on this Mac", r.version),
                    (true, false) => format!("Version {} available", r.version),
                    (false, true) => format!("Version {} disponible sur ce Mac", r.version),
                    (false, false) => format!("Version {} disponible", r.version),
                };
                self.offer = Some(r);
            }
            Ok(Response::Checked(None)) => {
                self.message = "Aucune version plus récente disponible.".into()
            }
            Ok(Response::Verified(stage)) => return Some(stage),
            Err(msg) => self.fail(msg),
        }
        None
    }
    pub fn fail(&mut self, msg: &str) {
        self.offer = None;
        self.message = msg.to_owned();
    }
}

pub struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn stage(parent: &Path) -> Result<Stage> {
    let dir = parent.join(format!(".praline-{:016x}", fastrand::u64(..)));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .map_err(|_| "Création du dossier impossible")?;
    Ok(Stage(dir))
}
// Never unpack paths, links or modes from an untrusted archive.
fn extract(zip: &Path, out: &Path) -> io::Result<()> {
    if fs::metadata(zip)?.len() > LIMIT {
        return Err(io::Error::other("zip"));
    }
    for path in FILES {
        let dest = out.join(path);
        fs::create_dir_all(dest.parent().unwrap())?;
        let mut file = fs::File::create_new(&dest)?;
        let mut child = Command::new("/usr/bin/unzip")
            .env_remove("UNZIP")
            .env_remove("UNZIPOPT")
            .arg("-p")
            .arg(zip)
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let size = io::copy(&mut child.stdout.take().unwrap().take(LIMIT + 1), &mut file);
        if !child.wait()?.success() || !matches!(size?, 1..=LIMIT) {
            return Err(io::Error::other("fichier invalide"));
        }
        if path == EXE || path == LIB {
            fs::set_permissions(dest, fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(())
}
fn value(cmd: &mut Command) -> Option<String> {
    let o = cmd.output().ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).trim().to_owned())
}
fn signed(current: &Path, candidate: &Path) -> bool {
    let Ok(signature) = Command::new("/usr/bin/codesign")
        .args(["-d", "-r-"])
        .arg(current)
        .output()
    else {
        return false;
    };
    let text = String::from_utf8_lossy(&signature.stdout);
    let Some(req) = text.lines().find_map(|s| s.strip_prefix("designated => ")) else {
        return false;
    };
    // An ad hoc build is never a trust root for a remote update.
    req.contains("anchor apple")
        && req.contains("certificate leaf")
        && value(
            Command::new("/usr/bin/codesign")
                .args([
                    "--verify",
                    "--strict",
                    "--all-architectures",
                    "--deep",
                    &format!("-R={req}"),
                ])
                .arg(candidate),
        )
        .is_some()
}
fn validate(dir: &Path, app: &Path, version: &str) -> Result<()> {
    if !signed(app, &dir.join(APP)) {
        return Err("Signature de Praline refusée.");
    }
    let plist = |key: &str| {
        value(
            Command::new("/usr/bin/plutil")
                .args(["-extract", key, "raw", "-o", "-"])
                .arg(dir.join(INFO)),
        )
    };
    if plist("CFBundleShortVersionString").as_deref() != Some(version) {
        return Err("Version du paquet incorrecte.");
    }
    let hash = value(
        Command::new("/usr/bin/shasum")
            .args(["-a", "256"])
            .arg(dir.join(LIB)),
    )
    .ok_or("Vérification de FERRO impossible.")?;
    let expected = plist("PralineFerroSHA256").ok_or("Empreinte de FERRO absente.")?;
    if expected.len() != 64 || hash.split_whitespace().next() != Some(&expected) {
        return Err("Bibliothèque FERRO incorrecte.");
    }
    if value(Command::new(dir.join(EXE)).arg("--check-engine")).is_none() {
        return Err("Test de rendu FERRO en échec.");
    }
    Ok(())
}
fn installed() -> Result<PathBuf> {
    let exe = std::env::current_exe().map_err(|_| "Application introuvable")?;
    if !exe.ends_with(EXE) {
        return Err("Lancer Praline depuis Applications.");
    }
    Ok(exe.ancestors().nth(3).unwrap().to_path_buf())
}
fn prepare(r: &Release) -> Result<Stage> {
    let app = installed()?;
    let temp = stage(&crate::home())?;
    let zip = if let Some(local) = &r.local {
        local.clone()
    } else {
        let zip = temp.0.join("download.zip");
        let v = &r.version;
        let url = format!(
            "https://github.com/M4D135/Praline/releases/download/v{v}/{}",
            package(v)
        );
        fs::write(&zip, get(&url, LIMIT)?).map_err(|_| "Espace disque insuffisant.")?;
        zip
    };
    extract(&zip, &temp.0).map_err(|_| "Paquet incomplet ou illisible.")?;
    validate(&temp.0, &app, &r.version)?;
    Ok(temp)
}

// Swap names on the same volume. Each previous item remains in staging
// until the launch request succeeds. Never touch the installed data folder.
fn swap(a: &Path, b: &Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    extern "C" {
        fn renamex_np(a: *const std::ffi::c_char, b: *const std::ffi::c_char, flags: u32) -> i32;
    }
    let (a, b) = (
        CString::new(a.as_os_str().as_bytes())?,
        CString::new(b.as_os_str().as_bytes())?,
    );
    // RENAME_SWAP from the macOS SDK.
    if unsafe { renamex_np(a.as_ptr(), b.as_ptr(), 2) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
impl Stage {
    fn replace(self, app: &Path, library: &Path, launch: impl FnOnce() -> bool) -> Result<()> {
        let new_app = self.0.join(APP);
        let new_lib = self.0.join(LIB);
        swap(&new_app, app).map_err(|_| "Impossible de remplacer Praline.")?;
        let changed = swap(&new_lib, library).is_ok();
        if changed && launch() {
            return Ok(());
        }
        let lib_ok = !changed || swap(&new_lib, library).is_ok();
        if swap(&new_app, app).is_err() || !lib_ok {
            // Preserve the last working pair for manual recovery.
            std::mem::forget(self);
            return Err("Restauration incomplète. Copie conservée.");
        }
        Err("Échec du lancement. Version précédente restaurée.")
    }
    pub fn install(self) -> Result<()> {
        let app = installed()?;
        self.replace(&app, &crate::paths().1, || {
            value(Command::new("/usr/bin/open").args(["-n", "-g"]).arg(&app)).is_some()
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Contacts the public GitHub releases feed"]
    fn live_check() {
        let mut service = Updates::default();
        service.start();
        while service.button().is_none() {
            std::thread::sleep(std::time::Duration::from_millis(12));
            assert!(service.poll().is_none());
        }
        eprintln!("{}", service.message);
        assert!(service.available() || service.message.starts_with("Aucune version"));
    }
    #[test]
    fn only_stable_matching_newer_assets() {
        let d = stage(&std::env::temp_dir()).unwrap();
        let data=br#"[{"tag_name":"v1.10.0","draft":false,"prerelease":false,"assets":[{"name":"Praline-1.10.0-macOS-arm64.zip"}]},{"tag_name":"v2.0.0","draft":false,"prerelease":true,"assets":[{"name":"Praline-2.0.0-macOS-arm64.zip"}]},{"tag_name":"v2.1.0","draft":false,"prerelease":false,"assets":[]}]"#;
        assert_eq!(
            latest(data, &d.0, "1.9.9").unwrap().unwrap().version,
            "1.10.0"
        );
        assert!(latest(data, &d.0, "1.10.0").unwrap().is_none());
        assert!(latest(b"{}", &d.0, VERSION).is_err());
        assert!(latest(b"[]", &d.0, VERSION).unwrap().is_none());
        fs::write(d.0.join(package("1.11.0")), []).unwrap();
        assert!(latest(&[], &d.0, "1.9.0").unwrap().unwrap().local.is_some());
        for v in [
            "-1.1.0",
            "1.2.0.zip",
            "1.2.3/../",
            "01.0.0",
            "1.2",
            "1.2.3-beta",
        ] {
            assert!(number(v).is_none())
        }
    }
    #[test]
    fn rollback_both_or_neither() {
        for success in [true, false] {
            let d = stage(&std::env::temp_dir()).unwrap();
            let temp = stage(&d.0).unwrap();
            for f in [APP, LIB] {
                fs::write(d.0.join(f), "previous").unwrap();
                fs::write(temp.0.join(f), "replacement").unwrap();
            }
            assert_eq!(
                temp.replace(&d.0.join(APP), &d.0.join(LIB), || success)
                    .is_ok(),
                success
            );
            for f in [APP, LIB] {
                assert_eq!(
                    fs::read_to_string(d.0.join(f)).unwrap(),
                    if success { "replacement" } else { "previous" }
                )
            }
        }
    }
    #[test]
    #[ignore = "Needs a signed build and installed FERRO data"]
    fn signed_package() {
        let bundle = Path::new(".build/Praline.app");
        let d = stage(&std::env::temp_dir()).unwrap();
        extract(&Path::new(".build").join(package(VERSION)), &d.0).unwrap();
        validate(&d.0, bundle, VERSION).unwrap();
        assert!(validate(&d.0, bundle, "0.1.0").is_err());
        fs::write(d.0.join(LIB), "incorrect").unwrap();
        assert_eq!(
            validate(&d.0, bundle, VERSION),
            Err("Bibliothèque FERRO incorrecte.")
        );
        fs::write(d.0.join(EXE), "incorrect").unwrap();
        assert_eq!(
            validate(&d.0, bundle, VERSION),
            Err("Signature de Praline refusée.")
        );
    }
}

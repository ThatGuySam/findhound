// Homebrew can't write to Applications from a formula, and Spotlight doesn't list
// apps in Homebrew's own folder. So `findhound app` puts a copy where both work.
use super::store;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

/// What tells two builds apart: the version, the seal over every resource, the program.
fn same(a: &Path, b: &Path) -> bool {
    let name = a.file_stem().unwrap_or_default();
    [
        Path::new("Contents/Info.plist").into(),
        Path::new("Contents/_CodeSignature/CodeResources").into(),
        Path::new("Contents/MacOS").join(name),
    ]
    .iter()
    .all(
        |file: &PathBuf| match (fs::read(a.join(file)), fs::read(b.join(file))) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        },
    )
}

fn id(app: &Path) -> Option<String> {
    let text = fs::read_to_string(app.join("Contents/Info.plist")).ok()?;
    let rest = text.split_once("<key>CFBundleIdentifier</key>")?.1;
    let rest = rest.split_once("<string>")?.1;
    Some(rest.split_once("</string>")?.0.into())
}

fn run(program: &str, args: &[&Path]) -> io::Result<()> {
    let status = Command::new(program).args(args).status()?;
    if status.success() {
        return Ok(());
    }
    Err(io::Error::other(format!("{program} did not finish")))
}

/// Copy the app into a folder, replacing only an older copy of itself.
/// Returns where it is and whether anything changed.
fn install(from: &Path, folder: &Path) -> io::Result<(PathBuf, bool)> {
    let name = from.file_name().unwrap_or_default();
    let to = folder.join(name);
    if to.symlink_metadata().is_ok() {
        if same(from, &to) {
            return Ok((to, false));
        }
        if id(from).is_none() || id(from) != id(&to) {
            return Err(io::Error::other(format!(
                "{} is a different app. Move it away first.",
                to.display()
            )));
        }
    }
    // Prepared beside it, so that a copy that stops halfway leaves the old app alone.
    let part = |end: &str| folder.join(format!(".{}.{end}", name.to_string_lossy()));
    let (new, old) = (part("new"), part("old"));
    for path in [&new, &old] {
        if path.exists() {
            fs::remove_dir_all(path)?;
        }
    }
    run("/usr/bin/ditto", &[from, &new])?;
    if to.exists() {
        // The open app would keep running the version that is about to go.
        let program = to.join("Contents/MacOS").join(to.file_stem().unwrap());
        let _ = Command::new("/usr/bin/pkill")
            .arg("-f")
            .arg(program)
            .status();
        fs::rename(&to, &old)?;
    }
    if let Err(err) = fs::rename(&new, &to) {
        let _ = fs::rename(&old, &to);
        return Err(err);
    }
    if old.exists() {
        fs::remove_dir_all(&old)?;
    }
    Ok((to, true))
}

/// The first app that native/install built from a checkout, in order of preference.
fn built(folder: &Path) -> Option<PathBuf> {
    ["Swift", "GPUI", "Rune", "Blood"]
        .iter()
        .map(|name| {
            (
                folder.join(format!("Findhound Dev {name}.app")),
                format!("lc.sam.findhound.dev.{}", name.to_lowercase()),
            )
        })
        .find(|(app, wanted)| id(app).as_ref() == Some(wanted))
        .map(|(app, _)| app)
}

pub fn open() -> io::Result<()> {
    let own = PathBuf::from(env::var_os("HOME").unwrap_or_default()).join("Applications");
    let packaged = store::packaged();
    if packaged.is_none() {
        if let Some(app) = built(&own) {
            return run("/usr/bin/open", &[&app]);
        }
    }
    let bundle = packaged
        .and_then(|resources| Some(resources.parent()?.parent()?.to_path_buf()))
        .filter(|path| path.extension().is_some_and(|end| end == "app"))
        .ok_or_else(|| {
            io::Error::other(
                "This copy of the command came without the app. Install it with Homebrew, \
                 or build it with native/install.",
            )
        })?;
    let mut place = bundle.clone();
    if bundle.components().any(|part| part.as_os_str() == "Cellar") {
        let (to, changed) = match install(&bundle, Path::new("/Applications")) {
            // Only an administrator may write to the shared folder.
            Err(err) if err.kind() == io::ErrorKind::PermissionDenied => {
                fs::create_dir_all(&own)?;
                install(&bundle, &own)?
            }
            other => other?,
        };
        if changed {
            println!("Copied the app to {}", to.display());
        }
        place = to;
    }
    run("/usr/bin/open", &[&place])
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    fn app(folder: &Path, id: &str, program: &str) -> PathBuf {
        let app = folder.join("Trial.app");
        for part in ["MacOS", "_CodeSignature"] {
            fs::create_dir_all(app.join("Contents").join(part)).unwrap();
        }
        let plist = format!("<key>CFBundleIdentifier</key><string>{id}</string>");
        fs::write(app.join("Contents/Info.plist"), plist).unwrap();
        fs::write(app.join("Contents/_CodeSignature/CodeResources"), "").unwrap();
        fs::write(app.join("Contents/MacOS/Trial"), program).unwrap();
        app
    }

    #[test]
    fn a_checkout_opens_an_app_it_built() {
        let root = env::temp_dir().join(format!("findhound-built-{}", std::process::id()));
        let add = |name: &str, id: &str| {
            let to = root.join(format!("Findhound Dev {name}.app"));
            fs::rename(app(&root, id, "one"), &to).unwrap();
            to
        };
        fs::create_dir_all(&root).unwrap();
        assert_eq!(built(&root), None);
        let blood = add("Blood", "lc.sam.findhound.dev.blood");
        add("Rune", "org.other");
        assert_eq!(built(&root), Some(blood));
        let swift = add("Swift", "lc.sam.findhound.dev.swift");
        assert_eq!(built(&root), Some(swift));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn replaces_only_its_own_older_copy() {
        let root = env::temp_dir().join(format!("findhound-app-{}", std::process::id()));
        let to = root.join("Applications");
        fs::create_dir_all(&to).unwrap();
        let first = app(&root.join("1"), "org.trial", "one");
        let second = app(&root.join("2"), "org.trial", "two");
        assert!(install(&first, &to).unwrap().1);
        assert!(!install(&first, &to).unwrap().1);
        let (place, changed) = install(&second, &to).unwrap();
        assert!(changed && same(&second, &place));
        let other = app(&root.join("3"), "org.other", "three");
        assert!(install(&other, &to).is_err());
        assert!(same(&second, &place));
        assert_eq!(fs::read_dir(&to).unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }
}

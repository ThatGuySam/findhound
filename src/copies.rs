// Someone can have the Homebrew version, a build from a checkout and an older copy on
// one Mac, all called findhound. A terminal runs the first one on its path, which may
// not be the one they mean. This tells them which one answered.
use super::store;
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

const NAME: &str = "findhound";

/// What the person typed. A Mac build from a checkout is a version of its own, so that it
/// can sit beside the one from Homebrew.
pub fn name() -> String {
    let typed = env::args_os().next().unwrap_or_default();
    let typed = Path::new(&typed)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    if typed.starts_with(NAME) {
        typed.into()
    } else if cfg!(target_os = "macos") && store::packaged().is_none() {
        format!("{NAME}-dev")
    } else {
        NAME.into()
    }
}

/// Help and errors name the command as findhound. Name the one that is running.
pub fn named(text: &str) -> String {
    text.replace(&format!("{NAME} "), &format!("{} ", name()))
}

fn runs(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn bundled(program: &Path) -> bool {
    program.ends_with("Findhound.app/Contents/MacOS/finder")
}

/// The command that makes Homebrew link its version. Homebrew refuses when a file it
/// didn't make has the same name as one of its own. `moved` is out of the way by then.
fn link(app: &Path, moved: Option<&Path>) -> String {
    let Some(cellar) = app.ancestors().find(|p| p.ends_with("Cellar")) else {
        return String::new();
    };
    let Some(version) = app
        .ancestors()
        .find(|p| p.parent().and_then(Path::parent) == Some(cellar))
    else {
        return String::new();
    };
    let home = cellar.parent().unwrap_or(cellar);
    let blocked: Vec<_> = [
        "bin/findhound",
        "etc/bash_completion.d/findhound",
        "share/zsh/site-functions/_findhound",
    ]
    .iter()
    .filter(|name| version.join(name).exists())
    .map(|name| home.join(name))
    .filter(|p| Some(p.as_path()) != moved)
    .filter(|p| {
        p.canonicalize()
            .is_ok_and(|real| !real.starts_with(cellar.join(NAME)))
    })
    .map(|p| format!("\n  {}", p.display()))
    .collect();
    if blocked.is_empty() {
        "\n  brew link findhound".into()
    } else {
        format!(
            "\n  brew link --overwrite findhound\n\
             That replaces what is in Homebrew's way:{}",
            blocked.concat()
        )
    }
}

/// How to reach the version the person probably means, if it isn't the one they get.
fn explain(me: &Path, path: &[PathBuf], brew: &[PathBuf]) -> Option<String> {
    let real = |p: &Path| p.canonicalize().unwrap_or(p.into());
    let me = real(me);
    let first = path.iter().map(|dir| dir.join(NAME)).find(|p| runs(p));
    let linked = || path.iter().any(|dir| bundled(&real(&dir.join(NAME))));
    if bundled(&me) {
        let link = if me.components().any(|part| part.as_os_str() == "Cellar") && !linked() {
            link(&me, first.as_deref())
        } else {
            String::new()
        };
        return match first {
            // The copy in Applications and the one Homebrew keeps are the same version.
            Some(first) if bundled(&real(&first)) => None,
            Some(first) => Some(format!(
                "When you type {NAME}, your terminal runs another copy: {0}\n\
                 To use this one, rename that copy and open a new terminal:\n  \
                 mv '{0}' '{0}-dev'{link}",
                first.display()
            )),
            None if !link.is_empty() => Some(format!(
                "Your terminal can't find {NAME} yet. Homebrew has not linked it. Run:{link}"
            )),
            None => None,
        };
    }
    let first = first.filter(|first| real(first) == me)?;
    let other = path
        .iter()
        .map(|dir| dir.join(NAME))
        .chain(
            brew.iter()
                .map(|dir| dir.join("opt/findhound/bin").join(NAME)),
        )
        .find(|p| runs(p) && bundled(&real(p)))?;
    let link = if linked() {
        String::new()
    } else {
        link(&real(&other), Some(&first))
    };
    Some(format!(
        "This is a build from a checkout: {0}\n\
         The Homebrew version is in {1}\n\
         To run that one with {NAME}, rename this one and open a new terminal:\n  \
         mv '{0}' '{0}-dev'{link}",
        first.display(),
        other.display()
    ))
}

pub fn notice() -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let path: Vec<_> = env::split_paths(&env::var_os("PATH")?).collect();
    let brew = ["/opt/homebrew", "/usr/local"].map(PathBuf::from);
    explain(&env::current_exe().ok()?, &path, &brew)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn says_which_copy_answers() {
        let root = env::temp_dir().join(format!("findhound-copies-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let add = |path: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let app = "Findhound.app/Contents/MacOS/finder";
        let cellar = add(&format!("brew/Cellar/findhound/1/{app}"));
        let copied = add(&format!("Applications/{app}"));
        let built = add("checkout/target/release/finder");
        let (own, bin) = (root.join("own"), root.join("brew/bin"));
        for dir in [&own, &bin, &root.join("brew/opt/findhound/bin")] {
            fs::create_dir_all(dir).unwrap();
        }
        symlink(&cellar, root.join("brew/opt/findhound/bin/findhound")).unwrap();
        let path = [own.clone(), bin.clone()];
        let brew = [root.join("brew")];
        let say = |me: &Path| explain(me, &path, &brew);

        // Installed, but Homebrew could not link it.
        assert!(say(&cellar).unwrap().contains("brew link findhound"));
        assert_eq!(say(&copied), None);
        // A file that Homebrew didn't make stops a plain link.
        add("brew/Cellar/findhound/1/share/zsh/site-functions/_findhound");
        assert!(say(&cellar).unwrap().contains("brew link findhound"));
        let hand = add("brew/share/zsh/site-functions/_findhound");
        let text = say(&cellar).unwrap();
        assert!(text.contains("brew link --overwrite findhound"), "{text}");
        assert!(text.contains(&hand.display().to_string()), "{text}");
        fs::remove_file(hand).unwrap();
        // A build from a checkout comes first.
        symlink(&built, own.join("findhound")).unwrap();
        for me in [&cellar, &copied, &built] {
            let text = say(me).unwrap();
            let fix = format!("mv '{0}' '{0}-dev'", own.join("findhound").display());
            assert!(text.contains(&fix), "{text}");
        }
        assert!(say(&built).unwrap().contains("brew link findhound"));
        // The copy to rename can be where Homebrew links its own.
        let taken = bin.join("findhound");
        add("brew/Cellar/findhound/1/bin/findhound");
        symlink(&built, &taken).unwrap();
        assert!(say(&cellar).unwrap().contains("--overwrite findhound"));
        let alone = explain(&cellar, &[bin.clone()], &brew).unwrap();
        assert!(alone.contains("\n  brew link findhound"), "{alone}");
        fs::remove_file(taken).unwrap();
        // Linked, and still second.
        symlink(&cellar, bin.join("findhound")).unwrap();
        assert!(!say(&cellar).unwrap().contains("brew link"));
        // Following the advice ends it.
        fs::rename(own.join("findhound"), own.join("findhound-dev")).unwrap();
        for me in [&cellar, &copied, &built] {
            assert_eq!(say(me), None);
        }
        // Only a build, as on a computer without Homebrew's version.
        fs::remove_dir_all(root.join("brew")).unwrap();
        fs::rename(own.join("findhound-dev"), own.join("findhound")).unwrap();
        assert_eq!(say(&built), None);
        fs::remove_dir_all(root).unwrap();
    }
}

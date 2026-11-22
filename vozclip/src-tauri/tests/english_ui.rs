//! ADR-0011 guard: user-facing text is English. Fails when Spanish characters
//! appear in non-test Rust code (comments and `// input alias` lines excepted)
//! or in packaging files.
use std::fs;
use std::path::{Path, PathBuf};

const SPANISH: &[char] = &[
    'á', 'é', 'í', 'ó', 'ú', 'ñ', 'Á', 'É', 'Í', 'Ó', 'Ú', 'Ñ', '¿', '¡', '«', '»',
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("tests.rs") {
            out.push(p);
        }
    }
}

fn offending(text: &str, rust: bool) -> Vec<String> {
    let mut v = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if rust && line.trim_start().starts_with("#[cfg(test)]") {
            break; // test module: Spanish dictation samples are fine
        }
        let t = line.trim_start();
        if rust && (t.starts_with("//") || line.contains("// input alias")) {
            continue;
        }
        let code = if rust {
            line.split("//").next().unwrap_or(line)
        } else {
            line
        };
        if code.contains(SPANISH) {
            v.push(format!("{}: {}", i + 1, line.trim()));
        }
    }
    v
}

/// Text files of a packaging folder, two levels deep (deeper folders are
/// makepkg build trees).
fn packaging_files(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            if depth < 1 {
                packaging_files(&p, depth + 1, out);
            }
        } else if name == "PKGBUILD"
            || [".install", ".desktop", ".sh", ".md", ".svg"]
                .iter()
                .any(|x| name.ends_with(x))
        {
            out.push(p);
        }
    }
}

#[test]
fn user_facing_text_is_english() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    let mut bad = Vec::new();
    for f in &files {
        for l in offending(&fs::read_to_string(f).unwrap(), true) {
            bad.push(format!("{}:{l}", f.display()));
        }
    }
    let repo = root.parent().unwrap();
    let mut texts = vec![repo.join("Makefile"), repo.join("dictation.html")];
    for dir in ["packaging", "pkgbuild"] {
        packaging_files(&repo.join(dir), 0, &mut texts);
    }
    for name in ["install.sh", "uninstall.sh"] {
        if repo.join(name).is_file() {
            texts.push(repo.join(name));
        }
    }
    assert!(
        texts.iter().any(|p| p.ends_with("PKGBUILD")),
        "no PKGBUILD found under packaging/ or pkgbuild/"
    );
    for f in &texts {
        for l in offending(&fs::read_to_string(f).unwrap(), false) {
            bad.push(format!(
                "{}:{l}",
                f.strip_prefix(repo).unwrap_or(f).display()
            ));
        }
    }
    assert!(bad.is_empty(), "Spanish text found:\n{}", bad.join("\n"));
}

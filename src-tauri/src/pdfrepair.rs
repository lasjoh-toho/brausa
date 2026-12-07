//! "PDF reparieren": a repaired copy next to the original (`Name (repariert).pdf`).
//!
//! First lopdf (already part of brausa through the PDF text search): read the file,
//! if need be with a cross-reference table rebuilt from the objects found in it, and
//! write it again cleanly. This mends files with wrong offsets, a broken or missing
//! table or trailer, and cut-off ends. If lopdf cannot read it, qpdf does the
//! thorough repair (rebuilding the table from the objects themselves), when it is
//! installed (`brew install qpdf`, `apt install qpdf`, or qpdf.sourceforge.io).

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// How the copy was made.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Via {
    Lopdf,
    Qpdf,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Repaired {
    pub path: String,
    pub via: Via,
}

fn err(m: String) -> io::Error {
    io::Error::other(m)
}

/// Where the repaired copy goes: next to the original, never over another file.
pub fn target(src: &Path) -> PathBuf {
    let stem = src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let dir = src.parent().unwrap_or(Path::new("."));
    crate::fsops::unique_dest(dir, &format!("{stem} ({}).pdf", crate::tr!("repariert", "repaired")))
}

pub fn repair(src: &Path) -> io::Result<Repaired> {
    let out = target(src);
    let lopdf_err = match with_lopdf(src, &out) {
        Ok(()) => return Ok(Repaired { path: out.to_string_lossy().to_string(), via: Via::Lopdf }),
        Err(e) => e,
    };
    let _ = std::fs::remove_file(&out);
    let Some(qpdf) = find_qpdf() else {
        return Err(err(crate::tr!(
            format!("Das PDF ließ sich nicht reparieren ({lopdf_err}). Gründlicher geht es mit qpdf: installieren (z. B. „brew install qpdf“), dann erneut versuchen."),
            format!("The PDF could not be repaired ({lopdf_err}). qpdf does it more thoroughly: install it (e.g. “brew install qpdf”), then try again.")
        )));
    };
    with_qpdf(&qpdf, src, &out)?;
    Ok(Repaired { path: out.to_string_lossy().to_string(), via: Via::Qpdf })
}

fn with_lopdf(src: &Path, out: &Path) -> io::Result<()> {
    let bytes = std::fs::read(src)?;
    // As it is, else with a cross-reference table rebuilt from the objects in the file.
    let mut doc = match load(&bytes) {
        Ok(d) => d,
        Err(first) => rebuild_xref(&bytes).and_then(|b| load(&b).ok()).ok_or(first)?,
    };
    doc.save(out).map_err(|e| err(e.to_string()))?;
    Ok(())
}

/// lopdf panics on some badly broken files: a failure, not a crash. A document without
/// pages does not count either.
fn load(bytes: &[u8]) -> io::Result<lopdf::Document> {
    let b = bytes.to_vec();
    let doc = std::panic::catch_unwind(move || lopdf::Document::load_mem(&b))
        .map_err(|_| err("lopdf".into()))?
        .map_err(|e| err(e.to_string()))?;
    if doc.get_pages().is_empty() {
        return Err(err(crate::tr!("keine Seiten gefunden", "no pages found").into()));
    }
    Ok(doc)
}

/// The file with a new cross-reference table and trailer appended: every `n g obj` found at
/// the start of a line (the last one of a number wins, as in an updated file), the root from
/// the old trailer or else the object of type /Catalog. Objects inside compressed object
/// streams are not found this way (qpdf handles those).
pub fn rebuild_xref(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut objs: std::collections::BTreeMap<u32, (usize, u16)> = Default::default();
    let mut i = 0;
    while i < bytes.len() {
        let line_start = i == 0 || bytes[i - 1] == b'\n' || bytes[i - 1] == b'\r';
        if line_start && bytes[i].is_ascii_digit() {
            if let Some((num, generation, _)) = obj_header(&bytes[i..]) {
                objs.insert(num, (i, generation));
            }
        }
        i += 1;
    }
    if objs.is_empty() {
        return None;
    }
    let text = String::from_utf8_lossy(bytes);
    let root = text
        .rfind("/Root")
        .and_then(|p| reference(&text[p + 5..]))
        .filter(|(n, _)| objs.contains_key(n))
        .or_else(|| {
            objs.iter().find(|(_, (off, _))| {
                let end = text[*off..].find("endobj").map(|e| off + e).unwrap_or(text.len());
                let body = text[*off..end].replace(' ', "");
                body.contains("/Type/Catalog")
            }).map(|(n, (_, g))| (*n, *g))
        })?;
    let size = objs.keys().max()? + 1;
    let mut out = bytes.to_vec();
    if !out.ends_with(b"\n") {
        out.push(b'\n');
    }
    let start = out.len();
    let mut x = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for n in 1..size {
        match objs.get(&n) {
            Some((off, g)) => x.push_str(&format!("{off:010} {g:05} n \n")),
            None => x.push_str("0000000000 65535 f \n"),
        }
    }
    x.push_str(&format!("trailer\n<< /Size {size} /Root {} {} R >>\nstartxref\n{start}\n%%EOF\n", root.0, root.1));
    out.extend_from_slice(x.as_bytes());
    Some(out)
}

/// `12 0 obj` at the start of `b`: number, generation, length.
fn obj_header(b: &[u8]) -> Option<(u32, u16, usize)> {
    let digits = |b: &[u8]| b.iter().take_while(|c| c.is_ascii_digit()).count();
    let ws = |b: &[u8]| b.iter().take_while(|c| matches!(c, b' ' | b'\t' | b'\r' | b'\n')).count();
    let mut p = 0;
    let d1 = digits(b);
    if d1 == 0 || d1 > 10 {
        return None;
    }
    let num = std::str::from_utf8(&b[..d1]).ok()?.parse().ok()?;
    p += d1;
    let w = ws(&b[p..]);
    if w == 0 {
        return None;
    }
    p += w;
    let d2 = digits(&b[p..]);
    if d2 == 0 || d2 > 5 {
        return None;
    }
    let generation = std::str::from_utf8(&b[p..p + d2]).ok()?.parse().ok()?;
    p += d2;
    let w = ws(&b[p..]);
    if w == 0 || !b[p + w..].starts_with(b"obj") {
        return None;
    }
    Some((num, generation, p + w + 3))
}

/// `3 0 R` after optional spaces.
fn reference(s: &str) -> Option<(u32, u16)> {
    let mut it = s.split_whitespace();
    let n = it.next()?.parse().ok()?;
    let g = it.next()?.parse().ok()?;
    it.next()?.starts_with('R').then_some((n, g))
}

fn with_qpdf(qpdf: &Path, src: &Path, out: &Path) -> io::Result<()> {
    let o = Command::new(qpdf).arg(src).arg(out).output()?;
    // 0: fine, 3: repaired with warnings.
    match o.status.code() {
        Some(0) | Some(3) if out.exists() => Ok(()),
        _ => {
            let _ = std::fs::remove_file(out);
            let msg = String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("").to_string();
            Err(err(crate::tr!(format!("Auch qpdf konnte das PDF nicht reparieren: {msg}"), format!("qpdf could not repair the PDF either: {msg}"))))
        }
    }
}

/// qpdf on the PATH, or where Homebrew and the usual installers put it (an app started from
/// the Dock does not see the shell's PATH).
fn find_qpdf() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "qpdf.exe" } else { "qpdf" };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    if cfg!(windows) {
        for base in ["C:\\Program Files", "C:\\Program Files (x86)"] {
            if let Ok(rd) = std::fs::read_dir(base) {
                dirs.extend(rd.flatten().filter(|e| e.file_name().to_string_lossy().to_lowercase().starts_with("qpdf")).map(|e| e.path().join("bin")));
            }
        }
    }
    dirs.into_iter().map(|d| d.join(exe)).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny PDF whose cross-reference table points to wrong places.
    fn broken_pdf() -> Vec<u8> {
        let body = "%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>\nendobj\n";
        format!("{body}xref\n0 4\n0000000000 65535 f \n0000000999 00000 n \n0000000777 00000 n \n0000000555 00000 n \ntrailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", body.len()).into_bytes()
    }

    #[test]
    fn repairs_next_to_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("Brief.pdf");
        std::fs::write(&src, broken_pdf()).unwrap();
        let r = repair(&src);
        match r {
            Ok(r) => {
                assert!(r.path.ends_with(".pdf") && r.path.contains("Brief ("));
                let doc = lopdf::Document::load(&r.path).unwrap();
                assert_eq!(doc.get_pages().len(), 1);
            }
            Err(e) => panic!("{e}"),
        }
    }

    #[test]
    fn rebuilds_a_missing_table() {
        // Cut off before the table: no xref, no trailer.
        let b = broken_pdf();
        let cut = String::from_utf8_lossy(&b).find("xref").unwrap();
        let fixed = rebuild_xref(&b[..cut]).unwrap();
        assert_eq!(load(&fixed).unwrap().get_pages().len(), 1);
    }

    #[test]
    fn hopeless_files_get_a_clear_message() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("X.pdf");
        std::fs::write(&src, b"not a pdf at all").unwrap();
        if find_qpdf().is_none() {
            let e = repair(&src).unwrap_err();
            assert!(e.to_string().contains("qpdf"), "{e}");
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "no stray copy");
        }
    }

    #[test]
    fn never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("A.pdf");
        std::fs::write(&src, b"x").unwrap();
        let first = target(&src);
        std::fs::write(&first, b"y").unwrap();
        assert_ne!(target(&src), first);
    }
}

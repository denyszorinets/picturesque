//! Downloaded AI models on disk: `<root>/<model id>/v<version>/<file>`.
//!
//! Files are downloaded over HTTPS to a temporary name next to their final
//! place while being hashed, and renamed into place only when their size
//! and SHA-256 match the manifest, so a stored file is always complete.
//! A file that an earlier version of the model already has, with the same
//! name, size and SHA-256, is copied from there instead of downloaded.

use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use picturesque_app::ports::models::{FetchError, ModelFile, ModelSpec, ModelStore};
use sha2::{Digest, Sha256};

/// How long downloading one model file may take.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60 * 60);

/// Models stored under a folder and downloaded with HTTP(S).
#[derive(Debug)]
pub struct HttpModelStore {
    root: PathBuf,
    agent: ureq::Agent,
}

impl HttpModelStore {
    pub fn new(root: PathBuf) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(20)))
            // The whole body: large models take long on slow connections.
            .timeout_recv_body(Some(DOWNLOAD_TIMEOUT))
            .user_agent(concat!("picturesque/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        Self { root, agent }
    }

    fn version_dir(&self, model: &ModelSpec) -> PathBuf {
        self.root
            .join(&model.id)
            .join(format!("v{}", model.version))
    }
}

/// The SHA-256 of what `reader` yields, in lowercase hex.
fn sha256_hex(reader: &mut impl Read) -> std::io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// `name` as a relative path that stays inside the model's folder.
fn relative(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    path.components()
        .all(|c| matches!(c, Component::Normal(_)))
        .then(|| path.to_path_buf())
}

fn io(e: impl std::fmt::Display) -> FetchError {
    FetchError::Io(e.to_string())
}

impl HttpModelStore {
    /// Copies `file` to `part` from another version of the model that has
    /// it unchanged (same size and SHA-256); `false` when none has.
    fn reuse(&self, model: &ModelSpec, file: &ModelFile, part: &Path) -> bool {
        let Ok(versions) = fs::read_dir(self.root.join(&model.id)) else {
            return false;
        };
        let current = self.version_dir(model);
        for version in versions.flatten() {
            let candidate = version.path().join(&file.name);
            if version.path() == current
                || !fs::metadata(&candidate).is_ok_and(|m| m.is_file() && m.len() == file.size)
            {
                continue;
            }
            let same = fs::File::open(&candidate)
                .and_then(|mut f| sha256_hex(&mut f))
                .is_ok_and(|d| d.eq_ignore_ascii_case(&file.sha256));
            // Copied, then checked again: the copy is what is kept.
            if same
                && fs::copy(&candidate, part).is_ok()
                && fs::File::open(part)
                    .and_then(|mut f| sha256_hex(&mut f))
                    .is_ok_and(|d| d.eq_ignore_ascii_case(&file.sha256))
            {
                return true;
            }
            let _ = fs::remove_file(part);
        }
        false
    }
}

impl ModelStore for HttpModelStore {
    fn path(&self, model: &ModelSpec, file: &ModelFile) -> PathBuf {
        // Unsafe names never match a stored file (see `fetch`).
        let name = relative(&file.name).unwrap_or_else(|| PathBuf::from("invalid-name"));
        self.version_dir(model).join(name)
    }

    fn has(&self, model: &ModelSpec, file: &ModelFile) -> bool {
        relative(&file.name).is_some()
            && fs::metadata(self.path(model, file))
                .is_ok_and(|m| m.is_file() && m.len() == file.size)
    }

    fn fetch(
        &self,
        model: &ModelSpec,
        file: &ModelFile,
        progress: &mut dyn FnMut(u64) -> bool,
    ) -> Result<(), FetchError> {
        if relative(&file.name).is_none() || relative(&model.id).is_none() {
            return Err(FetchError::Io(format!("unsafe file name `{}`", file.name)));
        }
        let dest = self.path(model, file);
        let dir = dest.parent().expect("files are inside a folder");
        fs::create_dir_all(dir).map_err(io)?;
        let part = dest.with_file_name(format!(
            ".{}.part",
            dest.file_name().expect("file name").to_string_lossy()
        ));

        if self.reuse(model, file, &part) {
            progress(file.size);
            return fs::rename(&part, &dest).map_err(io);
        }

        let result = (|| {
            let response = self
                .agent
                .get(&file.url)
                .call()
                .map_err(|e| FetchError::Network(e.to_string()))?;
            let mut body = response.into_body();
            let mut reader = body.as_reader();
            let mut out = fs::File::create(&part).map_err(io)?;
            let mut hasher = Sha256::new();
            let mut received = 0u64;
            let mut buf = vec![0u8; 256 * 1024];
            loop {
                let n = reader
                    .read(&mut buf)
                    .map_err(|e| FetchError::Network(e.to_string()))?;
                if n == 0 {
                    break;
                }
                received += n as u64;
                if received > file.size {
                    return Err(FetchError::Corrupt(format!(
                        "{} is larger than the expected {} bytes",
                        file.name, file.size
                    )));
                }
                hasher.update(&buf[..n]);
                out.write_all(&buf[..n]).map_err(io)?;
                if !progress(received) {
                    return Err(FetchError::Cancelled);
                }
            }
            out.sync_all().map_err(io)?;
            if received != file.size {
                return Err(FetchError::Corrupt(format!(
                    "{} has {received} bytes, expected {}",
                    file.name, file.size
                )));
            }
            let digest = hasher
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>();
            if !digest.eq_ignore_ascii_case(&file.sha256) {
                return Err(FetchError::Corrupt(format!(
                    "{} has checksum {digest}, expected {}",
                    file.name, file.sha256
                )));
            }
            fs::rename(&part, &dest).map_err(io)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&part);
        }
        result
    }

    fn read(&self, model: &ModelSpec, file: &ModelFile) -> Result<Vec<u8>, String> {
        if !self.has(model, file) {
            return Err(format!("{} is not downloaded", file.name));
        }
        fs::read(self.path(model, file)).map_err(|e| e.to_string())
    }

    fn prune(&self, model: &ModelSpec) -> Result<(), String> {
        let keep = format!("v{}", model.version);
        let Ok(entries) = fs::read_dir(self.root.join(&model.id)) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            if entry.file_name() != keep.as_str() {
                fs::remove_dir_all(entry.path()).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    fn remove(&self, model: &ModelSpec) -> Result<(), String> {
        match fs::remove_dir_all(self.root.join(&model.id)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_an_hour_to_download_each_file() {
        let store = HttpModelStore::new(PathBuf::from("models"));
        let timeouts = store.agent.config().timeouts();
        assert_eq!(timeouts.recv_body, Some(Duration::from_secs(60 * 60)));
        assert_eq!(timeouts.connect, Some(Duration::from_secs(20)));
    }

    fn spec(version: u32, files: &[(&str, &[u8])]) -> ModelSpec {
        ModelSpec {
            id: "faces".into(),
            name: "faces".into(),
            purpose: String::new(),
            version,
            license: "MIT".into(),
            license_url: String::new(),
            homepage: String::new(),
            files: files
                .iter()
                .map(|(name, bytes)| ModelFile {
                    name: (*name).into(),
                    // Nothing listens here: a download would fail.
                    url: "http://127.0.0.1:9/unused".into(),
                    sha256: sha256_hex(&mut &bytes[..]).unwrap(),
                    size: bytes.len() as u64,
                })
                .collect(),
        }
    }

    #[test]
    fn a_new_version_reuses_unchanged_files_and_downloads_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let store = HttpModelStore::new(dir.path().to_path_buf());
        let old = spec(2, &[("mesh.onnx", b"mesh"), ("id.onnx", b"old id")]);
        for f in &old.files {
            let path = store.path(&old, f);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(
                path,
                if f.name == "mesh.onnx" {
                    "mesh"
                } else {
                    "old id"
                },
            )
            .unwrap();
        }
        // Same mesh; a changed file of the same name; a new file.
        let new = spec(
            3,
            &[
                ("mesh.onnx", b"mesh"),
                ("id.onnx", b"new id"),
                ("eyes.onnx", b"eyes"),
            ],
        );
        let mut seen = 0;
        store
            .fetch(&new, &new.files[0], &mut |n| {
                seen = n;
                true
            })
            .unwrap();
        assert_eq!(seen, 4);
        assert!(store.has(&new, &new.files[0]));
        assert_eq!(fs::read(store.path(&new, &new.files[0])).unwrap(), b"mesh");
        // Not reused: its checksum differs, so it would be downloaded.
        for f in &new.files[1..] {
            let err = store.fetch(&new, f, &mut |_| true).unwrap_err();
            assert!(matches!(err, FetchError::Network(_)), "{err:?}");
            assert!(!store.has(&new, f));
        }
        // The old version is untouched until pruned.
        assert!(store.has(&old, &old.files[0]));
    }
}

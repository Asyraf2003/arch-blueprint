use std::collections::BTreeMap;
use std::path::PathBuf;

use blueprint_domain::{AdapterMode, DomainError, DomainId, DomainResult};
use blueprint_ports::{FileSystem, SwitchConfigPort, SwitchMap};

pub struct FileSwitchConfigAdapter<F: FileSystem> {
    fs: F,
    path_override: Option<PathBuf>,
}

impl<F: FileSystem> FileSwitchConfigAdapter<F> {
    pub fn new(fs: F) -> Self {
        Self {
            fs,
            path_override: None,
        }
    }

    pub fn with_path(fs: F, path: PathBuf) -> Self {
        Self {
            fs,
            path_override: Some(path),
        }
    }

    fn config_path(&self) -> DomainResult<PathBuf> {
        if let Some(path) = &self.path_override {
            return Ok(path.clone());
        }
        let home = self
            .fs
            .home_dir()
            .ok_or_else(|| DomainError::NotFound("HOME environment variable is unset".into()))?;
        Ok(home.join(".config/arch-blueprint/engine-switches.conf"))
    }
}

impl<F: FileSystem> SwitchConfigPort for FileSwitchConfigAdapter<F> {
    fn load_modes(&self) -> DomainResult<SwitchMap> {
        let path = match self.config_path() {
            Ok(p) => p,
            // Root system services (e.g. vaultwarden-backup.service) run without HOME; default
            // cleanly to native adapters instead of failing CLI bootstrap.
            Err(DomainError::NotFound(_)) if self.path_override.is_none() => {
                return Ok(BTreeMap::new());
            }
            Err(e) => return Err(e),
        };
        let mut map = BTreeMap::new();
        if !self.fs.exists(&path) {
            return Ok(map);
        }
        let raw = self.fs.read_to_string(&path)?;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                if let (Some(domain), Some(mode)) =
                    (DomainId::parse(k.trim()), AdapterMode::parse(v.trim()))
                {
                    map.insert(domain, mode);
                }
            }
        }
        Ok(map)
    }

    fn save_mode(&self, domain: DomainId, mode: AdapterMode) -> DomainResult<()> {
        let path = self.config_path()?;
        let mut map = self.load_modes()?;
        map.insert(domain, mode);

        let mut content = String::from("# Arch Blueprint Rust Engine — Hexagonal Adapter Switches\n");
        for (dom, m) in map {
            content.push_str(&format!("{}={}\n", dom.as_str(), m.as_str()));
        }
        self.fs.write_string(&path, &content)
    }
}

//! Thin, explicit registry layer.
//!
//! `HKCR` is a *merged* view.  On a 64 bit process it normally only merges
//! `HKCU\Software\Classes` and the 64 bit `HKLM\SOFTWARE\Classes`.  Context
//! menu handlers written by display drivers are quite often registered in the
//! 32 bit view, or only below `Directory\Background` instead of
//! `DesktopBackground`.  For that reason every logical `HKCR` lookup used by
//! this program is expanded into all three physical locations and the 64/32
//! bit views are read independently.

use std::io;
use winreg::enums::*;
use winreg::RegKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hive {
    #[allow(dead_code)]
    Hkcr,
    Hkcu,
    Hklm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    Default,
    Wow32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RegRef {
    pub hive: Hive,
    pub path: String,
    pub view: View,
}

impl RegRef {
    pub fn new(hive: Hive, path: impl Into<String>) -> Self {
        Self {
            hive,
            path: path.into().trim_start_matches('\\').to_owned(),
            view: View::Default,
        }
    }

    pub fn wow32(hive: Hive, path: impl Into<String>) -> Self {
        Self {
            hive,
            path: path.into().trim_start_matches('\\').to_owned(),
            view: View::Wow32,
        }
    }

    fn root(&self) -> RegKey {
        match self.hive {
            Hive::Hkcr => RegKey::predef(HKEY_CLASSES_ROOT),
            Hive::Hkcu => RegKey::predef(HKEY_CURRENT_USER),
            Hive::Hklm => RegKey::predef(HKEY_LOCAL_MACHINE),
        }
    }

    fn flags(&self, access: u32) -> u32 {
        if self.hive == Hive::Hklm && self.view == View::Wow32 {
            access | KEY_WOW64_32KEY
        } else {
            access
        }
    }

    pub fn open_read(&self) -> Option<RegKey> {
        self.root()
            .open_subkey_with_flags(&self.path, self.flags(KEY_READ))
            .ok()
    }

    pub fn open_write(&self) -> io::Result<RegKey> {
        self.root()
            .open_subkey_with_flags(&self.path, self.flags(KEY_ALL_ACCESS))
    }

    pub fn exists(&self) -> bool {
        self.open_read().is_some()
    }

    /// Create the key (and every missing parent) and return a writable handle.
    pub fn ensure_key(&self) -> io::Result<RegKey> {
        let mut current = self.root();
        for part in self.path.split('\\').filter(|p| !p.is_empty()) {
            current = match current.open_subkey_with_flags(part, self.flags(KEY_ALL_ACCESS)) {
                Ok(key) => key,
                Err(_) => current.create_subkey(part)?.0,
            };
        }
        Ok(current)
    }

    pub fn set_string(&self, name: &str, value: &str) -> io::Result<()> {
        self.ensure_key()?.set_value(name, &value)
    }

    pub fn set_dword(&self, name: &str, value: u32) -> io::Result<()> {
        self.ensure_key()?.set_value(name, &value)
    }

    pub fn delete_value(&self, name: &str) -> io::Result<()> {
        match self.open_write() {
            Ok(key) => match key.delete_value(name) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }

    pub fn set_default(&self, value: &str) -> io::Result<()> {
        self.set_string("", value)
    }

    pub fn parent(&self) -> Option<Self> {
        let (parent, _) = split_key(&self.path)?;
        Some(Self {
            hive: self.hive,
            path: parent,
            view: self.view,
        })
    }

    pub fn key_name(&self) -> &str {
        self.path.rsplit('\\').next().unwrap_or(&self.path)
    }

    pub fn child(&self, name: &str) -> Self {
        Self {
            hive: self.hive,
            path: join_key(&self.path, name),
            view: self.view,
        }
    }

    pub fn delete_tree(&self) -> io::Result<()> {
        let Some(parent) = self.parent() else {
            return Ok(());
        };
        let key = parent.open_write()?;
        match key.delete_subkey_all(self.key_name()) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }

    pub fn display_path(&self) -> String {
        match self.hive {
            Hive::Hkcr => format!("HKEY_CLASSES_ROOT\\{}", self.path),
            Hive::Hkcu => format!("HKEY_CURRENT_USER\\{}", self.path),
            Hive::Hklm => {
                if self.view == View::Wow32 {
                    if let Some(rest) = self.path.strip_prefix("SOFTWARE\\") {
                        format!("HKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\{rest}")
                    } else {
                        format!("HKEY_LOCAL_MACHINE\\{}\\*WOW6432Node*", self.path)
                    }
                } else {
                    format!("HKEY_LOCAL_MACHINE\\{}", self.path)
                }
            }
        }
    }

    /// Path understood by `regedit.exe`'s `LastKey` value.
    #[allow(dead_code)]
    pub fn regedit_path(&self) -> String {
        format!("Computer\\{}", self.display_path())
    }
}

pub fn split_key(path: &str) -> Option<(String, String)> {
    let index = path.rfind('\\')?;
    Some((path[..index].to_owned(), path[index + 1..].to_owned()))
}

pub fn join_key(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path}\\{name}")
    }
}

/// Physical locations that make up the logical `HKEY_CLASSES_ROOT\<relative>`.
///
/// The order is significant: HKCU wins over HKLM, and on a 64 bit process the
/// 64 bit view wins over the 32 bit view.  Only existing keys are returned.
pub fn classes_candidates(relative: &str) -> Vec<RegRef> {
    let relative = relative.trim_matches('\\');
    let mut result = Vec::new();
    let candidates = [
        RegRef::new(Hive::Hkcu, join_key("Software\\Classes", relative)),
        RegRef::new(Hive::Hklm, join_key("SOFTWARE\\Classes", relative)),
        RegRef::wow32(Hive::Hklm, join_key("SOFTWARE\\Classes", relative)),
    ];
    for candidate in candidates {
        if candidate.exists() && !result.contains(&candidate) {
            result.push(candidate);
        }
    }
    result
}

/// A write target for a *new* HKCR entry.  HKCU is preferred because it works
/// without elevation and still overrides machine-wide entries.
pub fn hkcu_classes(relative: &str) -> RegRef {
    RegRef::new(
        Hive::Hkcu,
        join_key("Software\\Classes", relative.trim_matches('\\')),
    )
}

/// Parse a full registry path such as
/// `HKEY_CLASSES_ROOT\DesktopBackground\shell`, `HKLM\SOFTWARE\...` or
/// `HKEY_CURRENT_USER\...`.
pub fn parse_full_path(path: &str) -> Vec<RegRef> {
    let trimmed = path.trim().trim_matches('"').trim();
    let (root, rest) = match trimmed.find('\\') {
        Some(index) => (&trimmed[..index], &trimmed[index + 1..]),
        None => (trimmed, ""),
    };
    let root_upper = root.to_ascii_uppercase();
    match root_upper.as_str() {
        "HKEY_CLASSES_ROOT" | "HKCR" => classes_candidates(rest),
        "HKEY_CURRENT_USER" | "HKCU" => {
            let r = RegRef::new(Hive::Hkcu, rest);
            if r.exists() {
                vec![r]
            } else {
                Vec::new()
            }
        }
        "HKEY_LOCAL_MACHINE" | "HKLM" => {
            let mut refs = Vec::new();
            let r64 = RegRef::new(Hive::Hklm, rest);
            if r64.exists() {
                refs.push(r64);
            }
            let r32 = RegRef::wow32(Hive::Hklm, rest);
            if r32.exists() && !refs.contains(&r32) {
                refs.push(r32);
            }
            refs
        }
        _ => Vec::new(),
    }
}

pub fn get_string(key: &RegKey, name: &str) -> Option<String> {
    key.get_value::<String, _>(name).ok().or_else(|| {
        key.get_raw_value(name).ok().and_then(|raw| {
            if raw.vtype == REG_SZ || raw.vtype == REG_EXPAND_SZ {
                String::from_utf16(
                    &raw.bytes
                        .chunks_exact(2)
                        .map(|c| u16::from_le_bytes([c[0], c[1]]))
                        .take_while(|c| *c != 0)
                        .collect::<Vec<_>>(),
                )
                .ok()
            } else {
                None
            }
        })
    })
}

pub fn get_dword(key: &RegKey, name: &str) -> Option<u32> {
    key.get_value::<u32, _>(name).ok()
}

#[allow(dead_code)]
pub fn get_multistring(key: &RegKey, name: &str) -> Option<Vec<String>> {
    key.get_value::<Vec<String>, _>(name).ok()
}

/// Recursively copy `src` into `dst` (which must already be open).
pub fn copy_tree(src: &RegKey, dst: &RegKey) -> io::Result<()> {
    for value in src.enum_values() {
        let (name, value) = value?;
        dst.set_raw_value(&name, &value)?;
    }
    for name in src.enum_keys() {
        let name = name?;
        let src_child = src.open_subkey(&name)?;
        let dst_child = dst.create_subkey(&name)?.0;
        copy_tree(&src_child, &dst_child)?;
    }
    Ok(())
}

/// Move a registry key between two parents.  Used to enable/disable shell
/// extension handlers (`ContextMenuHandlers` <-> `-ContextMenuHandlers`) and
/// ShellNew entries.
pub fn move_key(src: &RegRef, dst: &RegRef) -> io::Result<()> {
    let src_parent = src
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "registry key has no parent"))?;
    let src_key = src
        .open_read()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "source registry key is missing"))?;
    let dst_parent_key = dst_parent_ref(dst)?.ensure_key()?;
    let dst_key = dst_parent_key.create_subkey(dst.key_name())?.0;
    copy_tree(&src_key, &dst_key)?;
    src_parent.open_write()?.delete_subkey_all(src.key_name())?;
    Ok(())
}

fn dst_parent_ref(dst: &RegRef) -> io::Result<RegRef> {
    dst.parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "registry key has no parent"))
}

/// Set `LastKey` and start regedit at the given key.
pub fn open_in_regedit(path: &str) -> io::Result<()> {
    let applets = RegRef::new(
        Hive::Hkcu,
        "Software\\Microsoft\\Windows\\CurrentVersion\\Applets\\Regedit",
    );
    let _ = applets.set_string("LastKey", &format!("Computer\\{path}"));
    std::process::Command::new("regedit.exe").spawn()?;
    Ok(())
}

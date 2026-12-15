use sec_crypto::{decrypt_payload, encrypt_payload, CryptoError};
use serde::{de::DeserializeOwned, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use tempfile::NamedTempFile;
use thiserror::Error;
use zeroize::Zeroizing;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

pub const MAX_VAULT_FILE_SIZE: u64 = 10 * 1024 * 1024; // 10 MB

#[derive(Error, Debug)]
pub enum StorageError {
    #[error("Erro criptográfico: {0}")]
    Crypto(#[from] CryptoError),
    #[error("Erro de E/S em disco: {0}")]
    Io(#[from] std::io::Error),
    #[error("Cofre não encontrado no caminho especificado")]
    NotFound,
    #[error("Arquivo corrompido, vazio ou excede o limite de tamanho permitido")]
    InvalidFileSize,
    #[error("Caminho do ficheiro inválido ou inseguro: {0}")]
    InvalidPath(String),
}

fn validate_vault_path(path: &str) -> Result<PathBuf, StorageError> {
    if path.is_empty() {
        return Err(StorageError::InvalidPath("caminho vazio".to_string()));
    }
    if path.len() > 4096 {
        return Err(StorageError::InvalidPath(
            "caminho excede o limite máximo".to_string(),
        ));
    }

    let path_obj = Path::new(path);
    if path_obj.is_absolute() {
        return Err(StorageError::InvalidPath(format!(
            "caminho absoluto não permitido: {}",
            path
        )));
    }

    for component in path_obj.components() {
        match component {
            Component::ParentDir => {
                return Err(StorageError::InvalidPath(format!(
                    "path traversal detetado: {}",
                    path
                )));
            }
            Component::CurDir | Component::Normal(_) => {}
            Component::RootDir | Component::Prefix(_) => {
                return Err(StorageError::InvalidPath(format!(
                    "componente de raiz/prefixo não permitido: {}",
                    path
                )));
            }
        }
    }

    Ok(path_obj.to_path_buf())
}

fn apply_restrictive_permissions(path: &Path) -> Result<(), StorageError> {
    #[cfg(unix)]
    {
        let perms = fs::Permissions::from_mode(0o600);
        fs::set_permissions(path, perms)?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

pub fn save_secure_vault<T: Serialize>(
    path: &str,
    data: &T,
    password: &[u8],
    aad: &[u8],
) -> Result<(), StorageError> {
    let path_obj = validate_vault_path(path)?;
    let parent_dir = path_obj.parent().unwrap_or_else(|| Path::new("."));
    if !parent_dir.as_os_str().is_empty() && !parent_dir.exists() {
        fs::create_dir_all(parent_dir)?;
    }

    let mut encrypted = Zeroizing::new(encrypt_payload(data, password, aad)?);
    let mut temp_file = NamedTempFile::new_in(if parent_dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent_dir
    })?;

    temp_file.write_all(encrypted.as_slice())?;
    temp_file.flush()?;
    temp_file.as_file().sync_all()?;
    encrypted.as_mut_slice().fill(0);

    apply_restrictive_permissions(temp_file.path())?;
    temp_file.persist(&path_obj).map_err(|e| e.error)?;

    if let Ok(dir_handle) =
        OpenOptions::new()
            .read(true)
            .open(if parent_dir.as_os_str().is_empty() {
                Path::new(".")
            } else {
                parent_dir
            })
    {
        let _ = dir_handle.sync_all();
    }

    Ok(())
}

pub fn load_secure_vault<T: DeserializeOwned>(
    path: &str,
    password: &[u8],
    aad: &[u8],
) -> Result<T, StorageError> {
    let path_obj = validate_vault_path(path)?;
    let metadata = fs::metadata(&path_obj).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            StorageError::NotFound
        } else {
            StorageError::Io(e)
        }
    })?;

    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_VAULT_FILE_SIZE {
        return Err(StorageError::InvalidFileSize);
    }

    let mut file = File::open(&path_obj)?;
    let mut buffer = Zeroizing::new(Vec::with_capacity(metadata.len() as usize));
    file.read_to_end(&mut buffer)?;

    let decrypted: T = decrypt_payload(buffer.as_slice(), password, aad)?;
    Ok(decrypted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct VaultRecord {
        id: String,
        amount_minor: u64,
    }

    #[test]
    fn rejects_traversal_and_absolute_paths() {
        assert!(matches!(
            validate_vault_path("../secret.enc"),
            Err(StorageError::InvalidPath(_))
        ));
        assert!(matches!(
            validate_vault_path("/etc/passwd"),
            Err(StorageError::InvalidPath(_))
        ));
    }

    #[test]
    fn saves_and_loads_vault_roundtrip() {
        let rel_dir = "target/test_vault_roundtrip";
        let _ = fs::remove_dir_all(rel_dir);
        let rel_str = "target/test_vault_roundtrip/vault_test.enc";

        let record = VaultRecord {
            id: "vault-1".to_string(),
            amount_minor: 50_000,
        };

        save_secure_vault(rel_str, &record, b"pass-123", b"aad-v1").unwrap();
        let loaded: VaultRecord = load_secure_vault(rel_str, b"pass-123", b"aad-v1").unwrap();
        assert_eq!(loaded, record);

        let _ = fs::remove_dir_all(rel_dir);
    }

    #[test]
    fn returns_not_found_for_missing_file() {
        let res = load_secure_vault::<VaultRecord>("nonexistent_vault_xyz.enc", b"p", b"a");
        assert!(matches!(res, Err(StorageError::NotFound)));
    }
}

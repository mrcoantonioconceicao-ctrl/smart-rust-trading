use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Key, Nonce,
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHasher, SaltString},
    Argon2, Params,
};
use rand::RngCore;
use serde::{de::DeserializeOwned, Serialize};
use thiserror::Error;
use zeroize::{Zeroize, Zeroizing};

pub const CURRENT_VERSION: u8 = 0x01;
pub const VERSION_LEN: usize = 1;
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 12;
pub const MIN_ENCRYPTED_LEN: usize = VERSION_LEN + SALT_LEN + NONCE_LEN + 16;

#[derive(Error, Debug)]
pub enum CryptoError {
    #[error("Erro na derivação de chave Argon2id")]
    Argon2Error,
    #[error("Erro de cifragem/decifragem AES-GCM")]
    AesError,
    #[error("Dados cifrados corrompidos, truncados ou versão incompatível")]
    InvalidFormat,
    #[error("Falha ao serializar/deserializar dados JSON")]
    SerializationError(#[from] serde_json::Error),
    #[error("Parâmetros Argon2 inválidos")]
    InvalidParams,
}

pub fn secure_mobile_params() -> Result<Params, CryptoError> {
    Params::new(19456, 2, 1, Some(32)).map_err(|_| CryptoError::InvalidParams)
}

pub fn derive_key(password: &[u8], salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    let params = secure_mobile_params()?;
    let argon2 = Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);

    let salt_str = SaltString::encode_b64(salt).map_err(|_| CryptoError::Argon2Error)?;
    let password_hash = argon2
        .hash_password(password, &salt_str)
        .map_err(|_| CryptoError::Argon2Error)?;
    let hash_output = password_hash.hash.ok_or(CryptoError::Argon2Error)?;
    let bytes = hash_output.as_bytes();

    if bytes.len() < 32 {
        return Err(CryptoError::Argon2Error);
    }

    let mut key = Zeroizing::new([0u8; 32]);
    key.copy_from_slice(&bytes[..32]);
    Ok(key)
}

pub fn encrypt_payload<T: Serialize>(
    data: &T,
    password: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let serialized = Zeroizing::new(serde_json::to_vec(data)?);

    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);

    let mut nonce_bytes = Zeroizing::new([0u8; NONCE_LEN]);
    OsRng.fill_bytes(&mut *nonce_bytes);

    let key_bytes = derive_key(password, &salt)?;
    let key = Key::<Aes256Gcm>::from_slice(&*key_bytes);
    let cipher = Aes256Gcm::new(key);
    let nonce = Nonce::from_slice(&*nonce_bytes);

    let payload = Payload {
        msg: serialized.as_slice(),
        aad,
    };

    let mut ciphertext = cipher
        .encrypt(nonce, payload)
        .map_err(|_| CryptoError::AesError)?;

    let mut output = Vec::with_capacity(VERSION_LEN + SALT_LEN + NONCE_LEN + ciphertext.len());
    output.push(CURRENT_VERSION);
    output.extend_from_slice(&salt);
    output.extend_from_slice(&*nonce_bytes);
    output.append(&mut ciphertext);
    ciphertext.zeroize();

    Ok(output)
}

pub fn decrypt_payload<T: DeserializeOwned>(
    encrypted_data: &[u8],
    password: &[u8],
    aad: &[u8],
) -> Result<T, CryptoError> {
    if encrypted_data.len() < MIN_ENCRYPTED_LEN {
        return Err(CryptoError::InvalidFormat);
    }

    let version = encrypted_data[0];
    if version != CURRENT_VERSION {
        return Err(CryptoError::InvalidFormat);
    }

    let salt = &encrypted_data[VERSION_LEN..VERSION_LEN + SALT_LEN];
    let nonce_slice = &encrypted_data[VERSION_LEN + SALT_LEN..VERSION_LEN + SALT_LEN + NONCE_LEN];
    let ciphertext = &encrypted_data[VERSION_LEN + SALT_LEN + NONCE_LEN..];

    let key_bytes = derive_key(password, salt)?;
    let key = Key::<Aes256Gcm>::from_slice(&*key_bytes);
    let cipher = Aes256Gcm::new(key);
    let nonce = Nonce::from_slice(nonce_slice);

    let payload = Payload {
        msg: ciphertext,
        aad,
    };

    let decrypted = Zeroizing::new(
        cipher
            .decrypt(nonce, payload)
            .map_err(|_| CryptoError::AesError)?,
    );

    let obj: T = serde_json::from_slice(decrypted.as_slice())?;
    Ok(obj)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct SampleVault {
        label: String,
        balance_units: u64,
    }

    #[test]
    fn roundtrip_encrypt_and_decrypt_succeeds() {
        let sample = SampleVault {
            label: "primary".to_string(),
            balance_units: 250_000,
        };
        let enc = encrypt_payload(&sample, b"strong-passphrase", b"vault-v1").unwrap();
        let dec: SampleVault = decrypt_payload(&enc, b"strong-passphrase", b"vault-v1").unwrap();
        assert_eq!(dec, sample);
    }

    #[test]
    fn wrong_aad_or_password_fails_authentication() {
        let sample = SampleVault {
            label: "primary".to_string(),
            balance_units: 100,
        };
        let enc = encrypt_payload(&sample, b"pass-1", b"aad-1").unwrap();

        let bad_aad = decrypt_payload::<SampleVault>(&enc, b"pass-1", b"aad-2");
        assert!(matches!(bad_aad, Err(CryptoError::AesError)));

        let bad_pass = decrypt_payload::<SampleVault>(&enc, b"pass-wrong", b"aad-1");
        assert!(matches!(bad_pass, Err(CryptoError::AesError)));
    }

    #[test]
    fn truncated_or_bad_version_fails_format() {
        assert!(matches!(
            decrypt_payload::<SampleVault>(&[0u8; 4], b"pass", b"aad"),
            Err(CryptoError::InvalidFormat)
        ));

        let sample = SampleVault {
            label: "v".to_string(),
            balance_units: 1,
        };
        let mut enc = encrypt_payload(&sample, b"pass", b"aad").unwrap();
        enc[0] = 0xFF;
        assert!(matches!(
            decrypt_payload::<SampleVault>(&enc, b"pass", b"aad"),
            Err(CryptoError::InvalidFormat)
        ));
    }
}

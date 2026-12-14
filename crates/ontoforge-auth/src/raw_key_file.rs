//! Shared bounded raw32 reader for trusted operator-provisioned paths.
//! Follows trusted symlinks; not a hostile-filesystem or ACL defense.

use std::io::Read;
use std::path::Path;

use secrecy::{ExposeSecretMut, SecretBox};

use self::RawKeyFileError as E;

pub(crate) enum RawKeyFileError {
    Unavailable,
    NotRegular,
    InvalidLength,
}

pub(crate) fn load_raw_key_file(path: &Path) -> Result<SecretBox<[u8; 32]>, RawKeyFileError> {
    // Preflight on the path itself keeps known directories/pipes away from
    // `open`; the descriptor is checked again after opening.
    let md = std::fs::metadata(path).map_err(|_| E::Unavailable)?;
    if !md.is_file() {
        return Err(E::NotRegular);
    }
    let mut f = std::fs::File::open(path).map_err(|_| E::Unavailable)?;
    let fmd = f.metadata().map_err(|_| E::Unavailable)?;
    if !fmd.is_file() {
        return Err(E::NotRegular);
    }
    if fmd.len() != 32 {
        return Err(E::InvalidLength);
    }
    let mut material = SecretBox::new(Box::new([0u8; 32]));
    f.read_exact(material.expose_secret_mut()).map_err(|e| {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            E::InvalidLength
        } else {
            E::Unavailable
        }
    })?;
    // One-byte probe: success means the file is oversized, an exact
    // UnexpectedEof confirms the precise end. Never reads beyond 33 bytes.
    let mut probe = SecretBox::new(Box::new([0u8; 1]));
    match f.read_exact(probe.expose_secret_mut().as_mut_slice()) {
        Ok(()) => Err(E::InvalidLength),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(()),
        Err(_) => Err(E::Unavailable),
    }?;
    Ok(material)
}

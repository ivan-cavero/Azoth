//! Windows must trust the root certificate Caddy signs with.
//!
//! A new `.azoth/caddy/data` makes Caddy create another root with the same name and a new key.
//! Windows keeps trusting the old one, and the client then stops at the title screen without a
//! single gateway request (measured 2026-10-07). The game checks certificates with Schannel, so
//! the current user's store is enough.
use crate::client::{self, Result};
use serde::Serialize;
use std::fs;
use windows::{
    Win32::Security::Cryptography::{
        CERT_CONTEXT, CERT_NAME_SIMPLE_DISPLAY_TYPE, CERT_STORE_ADD_USE_EXISTING,
        CRYPT_STRING_BASE64HEADER, CertAddEncodedCertificateToStore, CertCloseStore,
        CertDeleteCertificateFromStore, CertDuplicateCertificateContext,
        CertEnumCertificatesInStore, CertGetNameStringW, CertOpenSystemStoreW,
        CryptStringToBinaryW, HCERTSTORE, X509_ASN_ENCODING,
    },
    core::w,
};

const ROOT: &str = ".azoth/caddy/data/caddy/pki/authorities/local/root.crt";
const NAME: &str = "Caddy Local Authority";

/// The current user's trusted root certificates.
struct Store(HCERTSTORE);

impl Drop for Store {
    fn drop(&mut self) {
        // SAFETY: opened by `Store::open` and closed only here.
        let _ = unsafe { CertCloseStore(Some(self.0), 0) };
    }
}

impl Store {
    fn open() -> Result<Self> {
        // SAFETY: the name is a constant, null-terminated string.
        Ok(Self(unsafe { CertOpenSystemStoreW(None, w!("ROOT"))? }))
    }

    /// Calls `visit` with every Caddy root and its encoded bytes.
    fn each_caddy_root(
        &self,
        mut visit: impl FnMut(*const CERT_CONTEXT, &[u8]) -> Result<()>,
    ) -> Result<()> {
        let mut previous = None;
        loop {
            // SAFETY: the store is open; the call frees the previous context.
            let context = unsafe { CertEnumCertificatesInStore(self.0, previous) };
            // SAFETY: a context that is not null stays valid until the next call.
            let Some(certificate) = (unsafe { context.as_ref() }) else {
                return Ok(());
            };
            let mut name = [0_u16; 256];
            // SAFETY: the context is valid and the buffer carries its length.
            let length = unsafe {
                CertGetNameStringW(
                    context,
                    CERT_NAME_SIMPLE_DISPLAY_TYPE,
                    0,
                    None,
                    Some(&mut name),
                )
            };
            if String::from_utf16_lossy(&name[..length as usize]).starts_with(NAME) {
                // SAFETY: Windows gives the pointer and length of the encoded certificate.
                let encoded = unsafe {
                    std::slice::from_raw_parts(
                        certificate.pbCertEncoded,
                        certificate.cbCertEncoded as usize,
                    )
                };
                visit(context, encoded)?;
            }
            previous = Some(context.cast_const());
        }
    }
}

/// The bytes inside a PEM file.
fn decode(pem: &str) -> Result<Vec<u8>> {
    let text: Vec<u16> = pem.encode_utf16().collect();
    let mut size = 0;
    // SAFETY: without an output buffer the call only reports the size.
    unsafe {
        CryptStringToBinaryW(
            &text,
            CRYPT_STRING_BASE64HEADER,
            None,
            &raw mut size,
            None,
            None,
        )?;
    }
    let mut bytes = vec![0; size as usize];
    let out = Some(bytes.as_mut_ptr());
    // SAFETY: the buffer has the size Windows asked for.
    unsafe {
        CryptStringToBinaryW(
            &text,
            CRYPT_STRING_BASE64HEADER,
            out,
            &raw mut size,
            None,
            None,
        )?;
    }
    bytes.truncate(size as usize);
    Ok(bytes)
}

fn current_root() -> Result<Vec<u8>> {
    let path = client::repo().join(ROOT);
    let pem = fs::read_to_string(&path).map_err(|e| {
        format!(
            "{}: {e}. Caddy creates it the first time it starts",
            path.display()
        )
    })?;
    decode(&pem)
}

/// The root certificate Caddy signs with, as Windows sees it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(tag = "service", rename = "certificate")]
pub(crate) struct Certificate {
    /// Windows trusts the root Caddy uses now.
    pub trusted: bool,
    /// Roots of earlier installations that Windows still trusts.
    pub old: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub(crate) fn status() -> Certificate {
    let read = || -> Result<Certificate> {
        let root = current_root()?;
        let mut found = Certificate::default();
        Store::open()?.each_caddy_root(|_, encoded| {
            if encoded == root {
                found.trusted = true;
            } else {
                found.old += 1;
            }
            Ok(())
        })?;
        Ok(found)
    };
    read().unwrap_or_else(|e| Certificate {
        error: Some(e.to_string()),
        ..Certificate::default()
    })
}

/// Trusts the root Caddy uses now and removes the old ones. Windows may ask the user to confirm.
pub(crate) fn apply() -> Result<Certificate> {
    let root = current_root()?;
    let store = Store::open()?;
    // SAFETY: the store is open and the slice carries its length.
    unsafe {
        CertAddEncodedCertificateToStore(
            Some(store.0),
            X509_ASN_ENCODING,
            &root,
            CERT_STORE_ADD_USE_EXISTING,
            None,
        )?;
    }
    store.each_caddy_root(|context, encoded| {
        if encoded != root {
            // SAFETY: the context is valid; the copy keeps the enumeration's own one alive.
            let copy = unsafe { CertDuplicateCertificateContext(Some(context)) };
            // SAFETY: the call takes ownership of the copy, also when it fails.
            unsafe { CertDeleteCertificateFromStore(copy)? }
        }
        Ok(())
    })?;
    Ok(status())
}

#[test]
fn a_pem_file_is_decoded() {
    let pem = "-----BEGIN CERTIFICATE-----\r\nAQIDBA==\r\n-----END CERTIFICATE-----\r\n";
    assert_eq!(decode(pem).ok(), Some(vec![1, 2, 3, 4]));
    assert!(decode("not a certificate").is_err());
}

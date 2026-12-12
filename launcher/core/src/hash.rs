use crate::Res;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

/// SHA-256 de um arquivo em hexadecimal minúsculo, lido em blocos (não carrega tudo na memória).
pub fn sha256_arquivo(caminho: &Path) -> Res<String> {
    let mut f = std::fs::File::open(caminho)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

pub fn sha256_bytes(dados: &[u8]) -> String {
    hex::encode(Sha256::digest(dados))
}

/// Comparação sem diferenciar maiúsculas e sem atalhos de tempo.
pub fn iguais(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_ascii_lowercase(), b.trim().to_ascii_lowercase());
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn sha_conhecido() {
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(iguais("ABC", "abc"));
        assert!(!iguais("abc", "abd"));
    }
}

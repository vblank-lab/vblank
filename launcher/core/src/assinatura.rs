//! Assinatura ed25519 no formato minisign.
//! A chave pública oficial fica embutida no launcher; a privada existe só no PC principal do
//! projeto e nunca entra no repositório.

use crate::{Erro, Res};
use minisign_verify::{PublicKey, Signature};
use std::io::Read;
use std::path::Path;

/// Chave pública oficial do vblank.lab (minisign, base64). Gerada no PC principal em 11/12/2026.
/// Arquivo de origem: `launcher/dados/vblank-lab.pub`.
pub const CHAVE_OFICIAL: &str = include_str!("../../dados/vblank-lab.pub.b64");

/// Conjunto de chaves confiáveis. Em produção é só a oficial; os testes montam o seu.
#[derive(Clone)]
pub struct Chaves(Vec<PublicKey>);

impl Chaves {
    pub fn oficial() -> Self {
        Self::de_base64(&[CHAVE_OFICIAL.trim()]).expect("chave oficial embutida inválida")
    }

    pub fn de_base64(lista: &[&str]) -> Res<Self> {
        let mut v = Vec::new();
        for b in lista {
            v.push(
                PublicKey::from_base64(b.trim())
                    .map_err(|e| Erro::novo("assinatura", format!("chave pública: {e}")))?,
            );
        }
        if v.is_empty() {
            return Err(Erro::novo("assinatura", "nenhuma chave"));
        }
        Ok(Self(v))
    }

    /// Confere bytes em memória (manifesto, perfis) contra o texto de um `.minisig`.
    pub fn verificar(&self, dados: &[u8], minisig: &str) -> Res<()> {
        let sig = decodificar(minisig)?;
        for pk in &self.0 {
            if pk.verify(dados, &sig, false).is_ok() {
                return Ok(());
            }
        }
        Err(Erro::novo("assinatura", "assinatura não confere"))
    }

    /// Confere um arquivo grande em blocos (o zip da build, o exe novo do launcher).
    pub fn verificar_arquivo(&self, caminho: &Path, minisig: &str) -> Res<()> {
        let sig = decodificar(minisig)?;
        for pk in &self.0 {
            let mut v = match pk.verify_stream(&sig) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let mut f = std::fs::File::open(caminho)?;
            let mut buf = vec![0u8; 1 << 20];
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                v.update(&buf[..n]);
            }
            if v.finalize().is_ok() {
                return Ok(());
            }
        }
        Err(Erro::novo("assinatura", "assinatura do arquivo não confere"))
    }
}

fn decodificar(minisig: &str) -> Res<Signature> {
    if minisig.len() > 4096 {
        return Err(Erro::novo("assinatura", "arquivo de assinatura grande demais"));
    }
    Signature::decode(minisig).map_err(|e| Erro::novo("assinatura", format!("formato: {e}")))
}

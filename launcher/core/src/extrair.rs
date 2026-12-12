//! Extração segura de zip: sem path traversal, sem links, sem bomba de descompressão.

use crate::caminho::relativo_seguro;
use crate::{Erro, Res};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::Path;

#[derive(Debug, Clone, Copy)]
pub struct Limites {
    pub max_arquivos: usize,
    pub max_total: u64,
    /// razão máxima descomprimido/comprimido por arquivo (bomba)
    pub max_razao: u64,
}

impl Default for Limites {
    fn default() -> Self {
        Self { max_arquivos: 20_000, max_total: 16 * 1024 * 1024 * 1024, max_razao: 1000 }
    }
}

/// Extrai `zip` para `destino` (que precisa estar vazio ou não existir).
/// Qualquer entrada suspeita aborta tudo e apaga o que já foi escrito.
pub fn extrair(zip: &Path, destino: &Path, lim: Limites) -> Res<Vec<String>> {
    if destino.exists() && std::fs::read_dir(destino)?.next().is_some() {
        return Err(Erro::novo("extrair", "destino não está vazio"));
    }
    std::fs::create_dir_all(destino)?;
    let r = extrair_dentro(zip, destino, lim);
    if r.is_err() {
        let _ = std::fs::remove_dir_all(destino);
    }
    r
}

fn extrair_dentro(zip: &Path, destino: &Path, lim: Limites) -> Res<Vec<String>> {
    let f = std::fs::File::open(zip)?;
    let mut ar = zip::ZipArchive::new(f).map_err(|e| Erro::novo("extrair", e.to_string()))?;
    if ar.len() > lim.max_arquivos {
        return Err(Erro::novo("extrair", "arquivos demais no zip"));
    }
    let mut total = 0u64;
    let mut vistos = HashSet::new();
    let mut nomes = Vec::new();
    for i in 0..ar.len() {
        let mut e = ar.by_index(i).map_err(|e| Erro::novo("extrair", e.to_string()))?;
        let nome = e.name().map_err(|x| Erro::novo("extrair", x.to_string()))?.to_string();
        let rel = relativo_seguro(&nome)?;
        // a crate também tem a sua checagem; exigimos as duas.
        if e.enclosed_name().is_none() {
            return Err(Erro::novo("caminho_invalido", nome));
        }
        if let Some(modo) = e.unix_mode() {
            if modo & 0o170000 == 0o120000 {
                return Err(Erro::novo("extrair", format!("link simbólico no zip: {nome}")));
            }
        }
        // nomes repetidos (inclusive só mudando maiúsculas) poderiam sobrescrever um arquivo já conferido
        if !vistos.insert(rel.to_string_lossy().to_lowercase()) {
            return Err(Erro::novo("extrair", format!("entrada repetida: {nome}")));
        }
        let alvo = destino.join(&rel);
        if e.is_dir() {
            std::fs::create_dir_all(&alvo)?;
            continue;
        }
        let comp = e.compressed_size().max(1);
        if e.size() / comp > lim.max_razao {
            return Err(Erro::novo("extrair", format!("compressão suspeita: {nome}")));
        }
        if let Some(pai) = alvo.parent() {
            std::fs::create_dir_all(pai)?;
            // o pai criado não pode ser um link (criado por entrada anterior) que aponte para fora
            if !crate::caminho::dentro_de(destino, pai) {
                return Err(Erro::novo("caminho_invalido", nome));
            }
        }
        let mut saida = std::fs::OpenOptions::new().write(true).create_new(true).open(&alvo)?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut escrito = 0u64;
        loop {
            let n = e.read(&mut buf).map_err(|x| Erro::novo("extrair", x.to_string()))?;
            if n == 0 {
                break;
            }
            escrito += n as u64;
            total += n as u64;
            // não confiar no tamanho declarado: contar o que sai de verdade
            if escrito > e.size() || total > lim.max_total {
                return Err(Erro::novo("extrair", "zip maior que o declarado"));
            }
            saida.write_all(&buf[..n])?;
        }
        nomes.push(rel.to_string_lossy().replace('\\', "/"));
    }
    Ok(nomes)
}

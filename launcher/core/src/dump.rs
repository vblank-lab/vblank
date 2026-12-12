//! Conferência do dump do jogo (somente leitura: o launcher nunca copia, baixa nem altera o dump).
//! Links simbólicos e junções só valem se apontarem para dentro da própria pasta do dump.

use crate::caminho::{dentro_de, e_link};
use crate::Res;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
pub struct ReqArquivo {
    pub nome: String,
    pub min_mb: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReqPasta {
    pub nome: String,
    pub min_arquivos: u64,
    pub min_mb: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Requisitos {
    pub esquema: u32,
    pub exe: String,
    #[serde(default)]
    pub exe_blake3_conhecido: Option<String>,
    pub arquivos: Vec<ReqArquivo>,
    pub pastas: Vec<ReqPasta>,
}

impl Requisitos {
    pub fn padrao() -> Self {
        serde_json::from_str(include_str!("../../dados/dump-requisitos.json"))
            .expect("dump-requisitos.json embutido inválido")
    }
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct RelatorioDump {
    pub pasta: Option<PathBuf>,
    pub encontrado: bool,
    pub faltando: Vec<String>,
    pub incompletos: Vec<String>,
    pub links_fora: Vec<String>,
    /// Some(true) = exe é o build conhecido; Some(false) = outro build (só aviso); None = não conferido
    pub exe_conhecido: Option<bool>,
}

impl RelatorioDump {
    pub fn completo(&self) -> bool {
        self.encontrado && self.faltando.is_empty() && self.incompletos.is_empty() && self.links_fora.is_empty()
    }
}

/// Mapa nome-minúsculo → caminho real das entradas diretas da pasta.
fn entradas(dir: &Path) -> HashMap<String, PathBuf> {
    let mut m = HashMap::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            m.insert(e.file_name().to_string_lossy().to_lowercase(), e.path());
        }
    }
    m
}

/// Acha a pasta do dump: a própria pasta ou uma subpasta direta que tenha o exe do jogo.
pub fn localizar(pasta: &Path, req: &Requisitos) -> Option<PathBuf> {
    let alvo = req.exe.to_lowercase();
    if entradas(pasta).contains_key(&alvo) {
        return Some(pasta.to_path_buf());
    }
    let mut filhas: Vec<PathBuf> = std::fs::read_dir(pasta)
        .ok()?
        .flatten()
        .filter(|e| std::fs::symlink_metadata(e.path()).map(|m| m.is_dir() && !e_link(&m)).unwrap_or(false))
        .map(|e| e.path())
        .collect();
    filhas.sort();
    filhas.into_iter().find(|f| entradas(f).contains_key(&alvo))
}

/// Metadados de uma entrada do dump, seguindo link só se o destino ficar dentro do dump.
/// Err(()) = link para fora.
fn meta_segura(raiz: &Path, p: &Path) -> Result<Option<std::fs::Metadata>, ()> {
    let m = match std::fs::symlink_metadata(p) {
        Ok(m) => m,
        Err(_) => return Ok(None),
    };
    if !e_link(&m) {
        return Ok(Some(m));
    }
    if dentro_de(raiz, p) {
        Ok(std::fs::metadata(p).ok())
    } else {
        Err(())
    }
}

/// Soma arquivos e bytes de uma pasta sem seguir links para fora do dump.
fn medir(raiz: &Path, dir: &Path, fora: &mut Vec<String>, prof: u32) -> (u64, u64) {
    let (mut n, mut b) = (0u64, 0u64);
    if prof > 16 {
        return (0, 0);
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            match meta_segura(raiz, &p) {
                Ok(Some(m)) if m.is_dir() => {
                    // não descer em link (mesmo interno) para evitar laços
                    if std::fs::symlink_metadata(&p).map(|x| !e_link(&x)).unwrap_or(false) {
                        let (a, c) = medir(raiz, &p, fora, prof + 1);
                        n += a;
                        b += c;
                    }
                }
                Ok(Some(m)) => {
                    n += 1;
                    b += m.len();
                }
                Ok(None) => {}
                Err(()) => fora.push(p.strip_prefix(raiz).unwrap_or(&p).display().to_string()),
            }
        }
    }
    (n, b)
}

const MB: u64 = 1024 * 1024;

/// Confere o dump. `conferir_exe` calcula o BLAKE3 do exe (~0,2 s) para avisar se for outro build.
pub fn avaliar(pasta: Option<&Path>, req: &Requisitos, conferir_exe: bool) -> Res<RelatorioDump> {
    let mut r = RelatorioDump::default();
    let raiz = match pasta.and_then(|p| localizar(p, req)) {
        Some(r) => r,
        None => return Ok(r),
    };
    r.pasta = Some(raiz.clone());
    r.encontrado = true;
    let mapa = entradas(&raiz);
    for a in &req.arquivos {
        let Some(p) = mapa.get(&a.nome.to_lowercase()) else {
            r.faltando.push(a.nome.clone());
            continue;
        };
        match meta_segura(&raiz, p) {
            Err(()) => r.links_fora.push(a.nome.clone()),
            Ok(None) => r.faltando.push(a.nome.clone()),
            Ok(Some(m)) if !m.is_file() => r.faltando.push(a.nome.clone()),
            Ok(Some(m)) => {
                if m.len() == 0 || m.len() < a.min_mb * MB {
                    r.incompletos.push(a.nome.clone());
                }
            }
        }
    }
    for d in &req.pastas {
        let Some(p) = mapa.get(&d.nome.to_lowercase()) else {
            r.faltando.push(format!("{}\\", d.nome));
            continue;
        };
        match meta_segura(&raiz, p) {
            Err(()) => r.links_fora.push(format!("{}\\", d.nome)),
            Ok(Some(m)) if m.is_dir() => {
                let mut fora = Vec::new();
                let (n, b) = medir(&raiz, p, &mut fora, 0);
                if !fora.is_empty() {
                    r.links_fora.extend(fora);
                }
                if n < d.min_arquivos || b < d.min_mb * MB {
                    r.incompletos.push(format!("{}\\", d.nome));
                }
            }
            _ => r.faltando.push(format!("{}\\", d.nome)),
        }
    }
    if conferir_exe && r.faltando.iter().all(|f| !f.eq_ignore_ascii_case(&req.exe)) {
        if let (Some(esperado), Some(p)) = (&req.exe_blake3_conhecido, mapa.get(&req.exe.to_lowercase())) {
            if !r.links_fora.contains(&req.exe) {
                r.exe_conhecido = Some(blake3_arquivo(p)?.eq_ignore_ascii_case(esperado));
            }
        }
    }
    Ok(r)
}

fn blake3_arquivo(p: &Path) -> Res<String> {
    let mut f = std::fs::File::open(p)?;
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().to_hex().to_string())
}

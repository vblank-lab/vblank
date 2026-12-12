#![allow(dead_code)]
//! Ajudantes dos testes: chaves de teste, assinatura, zips, servidor HTTP local e pastas temporárias.

use minisign::KeyPair;
use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use vblank_core::assinatura::Chaves;

pub struct ChaveTeste {
    pub kp: KeyPair,
}

impl ChaveTeste {
    pub fn nova() -> Self {
        Self { kp: KeyPair::generate_unencrypted_keypair().unwrap() }
    }
    pub fn publica(&self) -> String {
        self.kp.pk.to_base64()
    }
    pub fn chaves(&self) -> Chaves {
        Chaves::de_base64(&[&self.publica()]).unwrap()
    }
    pub fn assinar(&self, dados: &[u8]) -> String {
        minisign::sign(None, &self.kp.sk, Cursor::new(dados), Some("teste"), Some("teste"))
            .unwrap()
            .to_string()
    }
}

/// Pasta temporária única, apagada no fim.
pub struct Tmp(pub PathBuf);
impl Tmp {
    pub fn nova(nome: &str) -> Self {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("vbl-{nome}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Monta um zip com as entradas dadas (nome cru, sem saneamento, para testar ataques).
pub fn zip_com(entradas: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let op = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (n, d) in entradas {
            z.start_file(*n, op).unwrap();
            z.write_all(d).unwrap();
        }
        z.finish().unwrap();
    }
    buf.into_inner()
}

/// Servidor HTTP mínimo (só GET) servindo `pasta` em 127.0.0.1:porta-aleatória.
pub fn servir(pasta: PathBuf) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let porta = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let pasta = pasta.clone();
            std::thread::spawn(move || {
                let mut s = s;
                let mut req = [0u8; 4096];
                let n = s.read(&mut req).unwrap_or(0);
                let txt = String::from_utf8_lossy(&req[..n]).to_string();
                let linha = txt.lines().next().unwrap_or("").to_string();
                let caminho = linha.split(' ').nth(1).unwrap_or("/").trim_start_matches('/').to_string();
                // "Range: bytes=N-" é atendido (206), menos para arquivos com "sem-range" no nome
                let range = txt
                    .lines()
                    .find_map(|l| l.to_ascii_lowercase().strip_prefix("range: bytes=").map(|r| r.trim_end_matches('-').to_string()))
                    .and_then(|r| r.parse::<usize>().ok())
                    .filter(|_| !caminho.contains("sem-range"));
                let alvo = pasta.join(&caminho);
                let resp = if !caminho.contains("..") && alvo.is_file() {
                    let d = std::fs::read(&alvo).unwrap();
                    let mut r = match range {
                        Some(i) if i < d.len() => {
                            let r = format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {i}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", d.len() - 1, d.len(), d.len() - i).into_bytes();
                            let mut r = r;
                            r.extend(&d[i..]);
                            r
                        }
                        _ => {
                            let mut r = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", d.len()).into_bytes();
                            r.extend(d);
                            r
                        }
                    };
                    r.shrink_to_fit();
                    r
                } else {
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
                };
                let _ = s.write_all(&resp);
            });
        }
    });
    format!("http://127.0.0.1:{porta}")
}

/// Cria um dump falso com os requisitos dados (arquivos com o tamanho mínimo + 1 byte).
pub fn dump_falso(raiz: &Path, req: &vblank_core::dump::Requisitos) {
    std::fs::create_dir_all(raiz).unwrap();
    for a in &req.arquivos {
        let f = std::fs::File::create(raiz.join(&a.nome)).unwrap();
        f.set_len(a.min_mb * 1024 * 1024 + 1).unwrap();
    }
    for p in &req.pastas {
        let d = raiz.join(&p.nome);
        std::fs::create_dir_all(&d).unwrap();
        let por = (p.min_mb * 1024 * 1024) / p.min_arquivos.max(1) + 1;
        for i in 0..p.min_arquivos.max(1) {
            std::fs::File::create(d.join(format!("x{i}.rpf"))).unwrap().set_len(por).unwrap();
        }
    }
}

/// Requisitos pequenos (mesma estrutura dos reais, tamanhos em MB mínimos) para não gastar disco.
pub fn requisitos_pequenos() -> vblank_core::dump::Requisitos {
    let mut r = vblank_core::dump::Requisitos::padrao();
    for a in &mut r.arquivos {
        a.min_mb = a.min_mb.min(1);
    }
    for p in &mut r.pastas {
        p.min_mb = 1;
        p.min_arquivos = 2;
    }
    r.exe_blake3_conhecido = None;
    r
}

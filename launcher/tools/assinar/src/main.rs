//! vblank-assinar: ferramenta do mantenedor.
//!
//!   vblank-assinar gerar <pasta-do-cofre> <arquivo-publico-b64>
//!   vblank-assinar assinar <chave-secreta> <arquivo> [comentario]
//!
//! A chave secreta NUNCA entra no repositório. `gerar` recusa sobrescrever uma chave existente.
//! A chave é cifrada (formato minisign padrão, compatível com a ferramenta `minisign`); a senha
//! aleatória fica em `<chave>.senha`, no mesmo cofre (ou vem de VBLANK_SENHA).

use minisign::{KeyPair, SecretKeyBox};
use std::io::Cursor;
use std::path::Path;
use std::{env, fs, process};

fn main() {
    let a: Vec<String> = env::args().collect();
    let r = match a.get(1).map(String::as_str) {
        Some("gerar") if a.len() == 4 => gerar(Path::new(&a[2]), Path::new(&a[3])),
        Some("assinar") if a.len() >= 4 => assinar(Path::new(&a[2]), Path::new(&a[3]), a.get(4)),
        _ => Err("uso: vblank-assinar gerar <pasta-cofre> <saida.pub.b64> | assinar <chave.key> <arquivo> [comentario]".into()),
    };
    if let Err(e) = r {
        eprintln!("erro: {e}");
        process::exit(1);
    }
}

fn gerar(cofre: &Path, saida_pub: &Path) -> Result<(), String> {
    let sk_path = cofre.join("vblank-lab.key");
    if sk_path.exists() {
        return Err(format!("já existe {}; não sobrescrevo", sk_path.display()));
    }
    fs::create_dir_all(cofre).map_err(|e| e.to_string())?;
    let mut bruto = [0u8; 24];
    getrandom::getrandom(&mut bruto).map_err(|e| e.to_string())?;
    let senha: String = bruto.iter().map(|b| format!("{b:02x}")).collect();
    let kp = KeyPair::generate_encrypted_keypair(Some(senha.clone())).map_err(|e| e.to_string())?;
    let sk_box = kp.sk.to_box(None).map_err(|e| e.to_string())?;
    fs::write(&sk_path, sk_box.to_string()).map_err(|e| e.to_string())?;
    fs::write(sk_path.with_extension("key.senha"), &senha).map_err(|e| e.to_string())?;
    let pk_box = kp.pk.to_box().map_err(|e| e.to_string())?;
    fs::write(cofre.join("vblank-lab.pub"), pk_box.to_string()).map_err(|e| e.to_string())?;
    fs::write(saida_pub, kp.pk.to_base64()).map_err(|e| e.to_string())?;
    println!("chave secreta: {}", sk_path.display());
    println!("chave pública: {}", saida_pub.display());
    Ok(())
}

fn assinar(sk_path: &Path, arquivo: &Path, comentario: Option<&String>) -> Result<(), String> {
    let txt = fs::read_to_string(sk_path).map_err(|e| e.to_string())?;
    let senha = match env::var("VBLANK_SENHA") {
        Ok(s) => s,
        Err(_) => fs::read_to_string(sk_path.with_extension("key.senha")).map_err(|e| format!("senha da chave: {e}"))?,
    };
    let sk = SecretKeyBox::from_string(&txt)
        .and_then(|b| b.into_secret_key(Some(senha.trim().to_string())))
        .map_err(|e| e.to_string())?;
    let dados = fs::read(arquivo).map_err(|e| e.to_string())?;
    let nome = arquivo.file_name().and_then(|n| n.to_str()).unwrap_or("arquivo");
    let confiavel = comentario.cloned().unwrap_or_else(|| format!("vblank.lab {nome}"));
    let sig = minisign::sign(None, &sk, Cursor::new(dados), Some(&confiavel), Some("vblank.lab"))
        .map_err(|e| e.to_string())?;
    let saida = format!("{}.minisig", arquivo.display());
    fs::write(&saida, sig.to_string()).map_err(|e| e.to_string())?;
    println!("{saida}");
    Ok(())
}

//! O relatório que a pessoa pode aceitar mandar: o PC, as versões e como foi a última abertura do jogo.
//!
//! - Sem aceite (`Estado::ajudar != Some(true)`) nada sai: `guardar` e `enviar` só são chamados com ele, e recusar
//!   depois apaga o que esperava na fila.
//! - Tudo passa pelo `Limpador` de novo na saída, campo por campo: conta do Windows, nome do PC, pastas e e-mail não vão.
//! - O número da instalação é sorteado, não diz quem é, e a pessoa pode trocar.

use crate::registro::{Limpador, Resumo};
use crate::{rede, Erro, Res};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Onde os relatórios chegam. `None` desliga o convite e o suporte.
pub const URL: Option<&str> = Some("https://vblank-relatorios.vblank.workers.dev/v1/relatorios");
/// Um relatório maior que isto perde o fim do log (o servidor recusa acima de 64 KB).
pub const MAXIMO: usize = 48 << 10;
/// Relatórios esperando internet; passou disso, sai o mais velho.
const FILA: usize = 10;

/// Número sorteado desta instalação.
pub fn sortear_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    // as chaves do `RandomState` vêm do sorteio do sistema
    let n = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    let x = || {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(n());
        h.finish()
    };
    format!("{:016x}{:016x}", x(), x())
}

pub fn id_ok(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// O que se sabe do PC e das versões na hora de abrir o jogo.
pub struct Dados<'a> {
    pub instalacao: &'a str,
    pub build: &'a str,
    pub idioma: &'a str,
    pub perfil: &'a str,
    /// as escolhas do Personalizado e as mudanças do F10, como a pessoa as vê
    pub ajustes: Value,
    pub pc: Value,
    /// "preparo" ou "jogo"
    pub tipo: &'a str,
    pub codigo: i32,
    pub resumo: &'a Resumo,
    pub fim_do_log: Vec<String>,
}

pub fn montar(d: &Dados, l: &Limpador) -> Value {
    let mut v = json!({
        "formato": 1,
        "instalacao": d.instalacao,
        "launcher": crate::VERSAO,
        "build": d.build,
        "idioma": d.idioma,
        "pc": d.pc,
        "perfil": d.perfil,
        "ajustes": d.ajustes,
        "tipo": d.tipo,
        "codigo": d.codigo,
        "resumo": d.resumo,
        "fim_do_log": d.fim_do_log,
    });
    limpar(&mut v, l);
    while v.to_string().len() > MAXIMO {
        let Some(linhas) = v["fim_do_log"].as_array_mut().filter(|a| !a.is_empty()) else { break };
        linhas.remove(0); // as últimas linhas são as que contam
    }
    v
}

pub(crate) fn limpar(v: &mut Value, l: &Limpador) {
    match v {
        Value::String(s) => *s = sem_pastas(&l.limpar(s).replace("<conta>", "\u{1}")).replace('\u{1}', "<conta>"),
        Value::Array(a) => a.iter_mut().for_each(|x| limpar(x, l)),
        Value::Object(o) => o.values_mut().for_each(|x| limpar(x, l)),
        _ => {}
    }
}

/// No relatório, nenhum caminho do PC: de `D:\Jogos\x\larp.exe` fica `<pasta>\larp.exe`.
fn sem_pastas(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let mut s = String::with_capacity(t.len());
    let mut i = 0;
    while i < c.len() {
        let disco = c[i].is_ascii_alphabetic() && c.get(i + 1) == Some(&':') && matches!(c.get(i + 2), Some('\\' | '/')) && !(i > 0 && c[i - 1].is_alphanumeric());
        if !disco {
            s.push(c[i]);
            i += 1;
            continue;
        }
        // pasta com espaço no nome é comum: vai até algo que não pode estar num caminho (tirar demais não faz mal)
        let fim = (i + 2..c.len()).find(|&k| "\"'<>|:*?\n\r\t,;)]}".contains(c[k])).unwrap_or(c.len());
        let ultima = (i + 2..fim).rev().find(|&k| c[k] == '\\' || c[k] == '/').unwrap_or(i + 2);
        s.push_str("<pasta>\\");
        i = ultima + 1;
    }
    s
}

// ------------------------------------------------------------------ fila

pub fn pasta() -> PathBuf {
    crate::estado::pasta_config().join("relatorios")
}

fn na_fila(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(p).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    v.retain(|a| a.file_name().is_some_and(|n| { let n = n.to_string_lossy(); n.starts_with("r-") && n.ends_with(".json") }));
    v.sort();
    v
}

pub fn guardar(p: &Path, carimbo: &str, v: &Value) -> Res<()> {
    std::fs::create_dir_all(p)?;
    std::fs::write(p.join(format!("r-{carimbo}.json")), v.to_string())?;
    let f = na_fila(p);
    for velho in &f[..f.len().saturating_sub(FILA)] {
        let _ = std::fs::remove_file(velho);
    }
    Ok(())
}

/// Manda o que espera, do mais velho ao mais novo. Para no primeiro erro de rede (tenta de novo na próxima vez); o que o
/// servidor recusa de vez (4xx) sai da fila. Devolve quantos foram.
pub fn enviar(p: &Path, url: &str, pol: rede::Politica) -> Res<usize> {
    let mut n = 0;
    for a in na_fila(p) {
        let corpo = std::fs::read_to_string(&a)?;
        match rede::enviar_json(url, &corpo, pol) {
            Ok(()) => {
                n += 1;
                let _ = std::fs::write(p.join("ultimo.json"), &corpo);
            }
            Err(e) if e.codigo == "recusado" => {}
            Err(e) => return Err(e),
        }
        std::fs::remove_file(&a)?;
    }
    Ok(n)
}

/// A última partida fica num arquivo só deste PC; ela sai daqui apenas se a pessoa mandar junto com uma mensagem.
pub fn guardar_partida(p: &Path, v: &Value) -> Res<()> {
    std::fs::create_dir_all(p)?;
    std::fs::write(p.join("partida.json"), v.to_string())?;
    Ok(())
}

pub fn partida(p: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(p.join("partida.json")).ok()?).ok()
}

/// O último que foi (ou o que espera), para a pessoa ver o que saiu do PC dela.
pub fn ultimo(p: &Path) -> Option<String> {
    let a = na_fila(p).pop().unwrap_or_else(|| p.join("ultimo.json"));
    let v: Value = serde_json::from_str(&std::fs::read_to_string(a).ok()?).ok()?;
    serde_json::to_string_pretty(&v).ok()
}

/// A pessoa desistiu: nada mais espera para sair.
pub fn esvaziar(p: &Path) {
    for a in na_fila(p) {
        let _ = std::fs::remove_file(a);
    }
}

/// Pede ao servidor para apagar tudo o que veio desta instalação.
pub fn apagar_no_servidor(url: &str, id: &str, pol: rede::Politica) -> Res<()> {
    if !id_ok(id) {
        return Err(Erro::novo("interno", "número da instalação inválido"));
    }
    rede::enviar_json(&format!("{}/apagar", url.trim_end_matches('/')), &json!({ "instalacao": id }).to_string(), pol)
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::io::{Read, Write};

    fn dados<'a>(r: &'a Resumo, log: Vec<String>, id: &'a str) -> Dados<'a> {
        Dados { instalacao: id, build: "0.2.0", idioma: "pt-BR", perfil: "leve", ajustes: json!({ "upscaler": "auto" }), pc: json!({ "placa": "RTX 4060", "nota": r"C:\Users\Fulana\x" }), tipo: "jogo", codigo: 0, resumo: r, fim_do_log: log }
    }

    #[test]
    fn nada_da_pessoa_entra_no_relatorio() {
        let l = Limpador::novo("Fulana", "PC-DA-FULANA");
        let id = sortear_id();
        assert!(id_ok(&id) && id != sortear_id());
        let r = Resumo { erros: vec![(r"open D:\Coisas da Fulana\jogo\larp.exe failed".into(), 1)], ..Default::default() };
        let log = vec![r"cache at C:\Users\Fulana\AppData\Local\x, ok".to_string(), "fulana@exemplo.com".into(), r#"exe "E:/Meus Jogos/vblank.lab/bin/larp.exe" pid 3"#.into()];
        let t = montar(&dados(&r, log, &id), &l).to_string();
        for ruim in ["ulana", "Coisas", "Meus Jogos", "C:", "D:", "E:", "exemplo.com", "AppData"] {
            assert!(!t.contains(ruim), "{ruim}: {t}");
        }
        assert!(t.contains("larp.exe") && t.contains("RTX 4060") && t.contains(&id), "{t}");
    }

    #[test]
    fn relatorio_grande_perde_o_comeco_do_log_e_nao_o_fim() {
        let r = Resumo::default();
        let log: Vec<String> = (0..2000).map(|i| format!("linha {i} {}", "x".repeat(60))).collect();
        let v = montar(&dados(&r, log, "a"), &Limpador::default());
        assert!(v.to_string().len() <= MAXIMO);
        assert!(v["fim_do_log"].as_array().unwrap().last().unwrap().as_str().unwrap().starts_with("linha 1999 "));
    }

    /// Servidor de mentira: responde cada pedido com o próximo código e guarda os corpos.
    fn servidor(codigos: Vec<u16>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let s = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/v1/relatorios", s.local_addr().unwrap().port());
        let t = std::thread::spawn(move || {
            codigos
                .into_iter()
                .map(|c| {
                    let (mut f, _) = s.accept().unwrap();
                    let (mut b, mut x) = (vec![], [0u8; 4096]);
                    loop {
                        let n = f.read(&mut x).unwrap();
                        b.extend_from_slice(&x[..n]);
                        let t = String::from_utf8_lossy(&b).to_string();
                        if let Some((cab, corpo)) = t.split_once("\r\n\r\n") {
                            let tam: usize = cab.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ")?.parse().ok()).unwrap_or(0);
                            if corpo.len() >= tam {
                                write!(f, "HTTP/1.1 {c} x\r\ncontent-length: 0\r\nconnection: close\r\n\r\n").unwrap();
                                return corpo.to_string();
                            }
                        }
                    }
                })
                .collect()
        });
        (url, t)
    }

    #[test]
    fn a_fila_manda_em_ordem_guarda_o_que_falhou_e_respeita_a_desistencia() {
        let p = std::env::temp_dir().join(format!("vblank-relatorio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        let pol = rede::Politica { permitir_local: true, permitir_lan: false };
        for i in 0..FILA + 2 {
            guardar(&p, &format!("{i:02}"), &json!({ "n": i })).unwrap();
        }
        assert_eq!(na_fila(&p).len(), FILA);
        esvaziar(&p);
        assert!(na_fila(&p).is_empty() && ultimo(&p).is_none());
        for i in 0..3 {
            guardar(&p, &format!("{i}"), &json!({ "n": i })).unwrap();
        }
        // o 1º chega, o 2º o servidor recusa (sai da fila), o 3º encontra o servidor fora do ar (fica)
        let (url, t) = servidor(vec![200, 400, 503]);
        assert!(enviar(&p, &url, pol).is_err());
        assert_eq!(t.join().unwrap(), [r#"{"n":0}"#, r#"{"n":1}"#, r#"{"n":2}"#]);
        assert_eq!(na_fila(&p).len(), 1);
        let (url, t) = servidor(vec![200]);
        assert_eq!(enviar(&p, &url, pol).unwrap(), 1);
        t.join().unwrap();
        assert!(na_fila(&p).is_empty());
        assert!(ultimo(&p).unwrap().contains("\"n\": 2"));
        // http fora do PC nunca
        guardar(&p, "9", &json!({})).unwrap();
        assert!(enviar(&p, "http://exemplo.com/x", pol).is_err());
        assert!(apagar_no_servidor("https://exemplo.com", "../x", pol).is_err());
        std::fs::remove_dir_all(&p).unwrap();
    }

    /// Rodado por `relatorios/testes/local.mjs`, com o serviço de verdade no ar neste PC.
    #[test]
    #[ignore]
    fn contra_o_servico() {
        let url = std::env::var("VBLANK_RELATORIOS_URL").unwrap();
        let pol = rede::Politica { permitir_local: true, permitir_lan: false };
        let p = std::env::temp_dir().join(format!("vblank-servico-{}", std::process::id()));
        let r = Resumo::default();
        let log: Vec<String> = (0..900).map(|i| format!("linha {i}: açúcar 初回 {}", "x".repeat(50))).collect();
        for (i, (id, idioma)) in [("a".repeat(32), ""), ("b".repeat(32), "pt-BR")].into_iter().enumerate() {
            let mut d = dados(&r, log.clone(), &id);
            (d.build, d.idioma) = ("prova", idioma);
            guardar(&p, &i.to_string(), &montar(&d, &Limpador::default())).unwrap();
        }
        assert_eq!(enviar(&p, &url, pol).unwrap(), 2, "o serviço recusou um relatório do launcher");
        apagar_no_servidor(&url, &"a".repeat(32), pol).unwrap();
        std::fs::remove_dir_all(&p).unwrap();
    }
}

//! Download. Só HTTPS; HTTP apenas para 127.0.0.1/localhost quando `permitir_local` estiver ligado
//! (testes ponta a ponta) e para IPs de rede local (10.x, 172.16–31.x, 192.168.x) quando `permitir_lan`
//! estiver ligado (fonte de teste em `vblank.lab.fonte.txt`). Em todos os casos o conteúdo só é usado
//! depois de conferir a assinatura com a chave embutida: o transporte não é a defesa. Sem cookies, sem cabeçalhos com dados da máquina, sem telemetria.

use crate::{Erro, Res};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub struct Politica {
    pub permitir_local: bool,
    pub permitir_lan: bool,
}

impl Politica {
    pub const PRODUCAO: Politica = Politica { permitir_local: false, permitir_lan: false };
    pub const LOCAL: Politica = Politica { permitir_local: true, permitir_lan: false };
}

/// IPv4 literal de rede privada (RFC 1918). Nome de host não vale: só número.
fn ip_lan(host: &str) -> bool {
    let p: Vec<u8> = match host.split('.').map(|x| if x.len() <= 3 && x.bytes().all(|b| b.is_ascii_digit()) { x.parse().ok() } else { None }).collect::<Option<Vec<u8>>>() {
        Some(v) if v.len() == 4 => v,
        _ => return false,
    };
    p[0] == 10 || (p[0] == 172 && (16..=31).contains(&p[1])) || (p[0] == 192 && p[1] == 168)
}

/// A URL é aceitável segundo a política?
pub fn url_ok(url: &str, pol: Politica) -> Res<()> {
    let u = url.trim();
    if u.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(Erro::novo("rede", format!("url com espaço: {u}")));
    }
    if let Some(resto) = u.strip_prefix("https://") {
        if resto.is_empty() || resto.starts_with('/') || resto.contains('@') {
            return Err(Erro::novo("rede", format!("url https estranha: {u}")));
        }
        return Ok(());
    }
    if let Some(resto) = u.strip_prefix("http://") {
        let host = resto.split(['/', '?', '#']).next().unwrap_or("");
        let host = host.rsplit_once(':').map(|(h, _)| h).unwrap_or(host);
        if resto.contains('@') {
            return Err(Erro::novo("rede", format!("url http estranha: {u}")));
        }
        if pol.permitir_local && (host == "127.0.0.1" || host == "localhost") {
            return Ok(());
        }
        if pol.permitir_lan && ip_lan(host) {
            return Ok(());
        }
    }
    Err(Erro::novo("rede", format!("só https é permitido: {u}")))
}

/// Resolve `alvo` relativo à URL do manifesto ("build.zip" → ".../build.zip").
pub fn resolver(base: &str, alvo: &str) -> String {
    if alvo.contains("://") {
        return alvo.to_string();
    }
    let corte = base.rfind('/').map(|i| i + 1).unwrap_or(base.len());
    format!("{}{}", &base[..corte], alvo.trim_start_matches('/'))
}

/// Erro de rede com o motivo certo: servidor sem o arquivo, relógio errado ou falta de conexão.
fn erro_http(url: &str, e: ureq::Error) -> Erro {
    let codigo = match &e {
        ureq::Error::Status(404 | 410, _) => "sem_build",
        ureq::Error::Status(..) => "rede",
        ureq::Error::Transport(_) => codigo_transporte(&e.to_string()),
    };
    Erro::novo(codigo, format!("{url}: {e}"))
}

/// Certificado "vencido" ou "ainda não válido" no GitHub é quase sempre o relógio do PC errado.
fn codigo_transporte(msg: &str) -> &'static str {
    let m = msg.to_ascii_lowercase();
    if m.contains("certificate") && (m.contains("expired") || m.contains("notvalidyet") || m.contains("not valid yet")) {
        "relogio"
    } else {
        "rede"
    }
}

fn agente(url: &str) -> ureq::Agent {
    // a regra é pela URL: uma fonte https (GitHub) usa redirecionamento mesmo com a LAN liberada,
    // e nunca cai para http; uma fonte http da LAN não segue redirecionamento nenhum
    let https = url.trim().starts_with("https://");
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .redirects(if https { 8 } else { 0 })
        .https_only(https)
        .user_agent(concat!("vblank.lab-launcher/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// Baixa um texto pequeno (manifesto, assinatura) com limite de tamanho.
pub fn baixar_texto(url: &str, limite: u64, pol: Politica) -> Res<String> {
    url_ok(url, pol)?;
    let r = agente(url).get(url).call().map_err(|e| erro_http(url, e))?;
    let mut s = String::new();
    r.into_reader()
        .take(limite + 1)
        .read_to_string(&mut s)
        .map_err(|e| Erro::novo("rede", e.to_string()))?;
    if s.len() as u64 > limite {
        return Err(Erro::novo("rede", format!("{url}: resposta grande demais")));
    }
    Ok(s)
}

/// Manda um JSON pequeno. "recusado" = o servidor leu e não quer (4xx): tentar de novo não adianta. 429 (muitos
/// pedidos) e 5xx são "rede": fica para a próxima.
pub fn enviar_json(url: &str, corpo: &str, pol: Politica) -> Res<()> {
    postar_json(url, corpo, 64 << 10, pol).map(drop)
}

/// Como `enviar_json`, e devolve o que o servidor respondeu (até `limite` bytes).
pub fn postar_json(url: &str, corpo: &str, limite: u64, pol: Politica) -> Res<String> {
    url_ok(url, pol)?;
    match agente(url).post(url).set("content-type", "application/json").send_string(corpo) {
        Ok(r) if r.status() == 204 => Ok(String::new()), // sem corpo: ler esperaria até a conexão cair
        Ok(r) => {
            let mut s = String::new();
            r.into_reader().take(limite).read_to_string(&mut s).map_err(|e| Erro::novo("rede", e.to_string()))?;
            Ok(s)
        }
        Err(ureq::Error::Status(c @ 400..=499, _)) if c != 429 && c != 408 => Err(Erro::novo("recusado", format!("{url}: {c}"))),
        Err(ureq::Error::Status(c, _)) => Err(Erro::novo("rede", format!("{url}: {c}"))),
        Err(e) => Err(erro_http(url, e)),
    }
}

/// Baixa um arquivo para `destino`, exigindo exatamente `tamanho` bytes.
/// Retomável: se `destino` já tem parte do arquivo, pede só o resto (`Range`); se o servidor não
/// aceitar, recomeça do zero. Quem chama confere SHA-256 e assinatura depois, então um pedaço velho
/// ou trocado nunca passa.
/// `progresso(baixado, total)` é chamado a cada bloco; se devolver `false`, cancela.
pub fn baixar_arquivo(
    url: &str,
    destino: &Path,
    tamanho: u64,
    pol: Politica,
    mut progresso: impl FnMut(u64, u64) -> bool,
) -> Res<()> {
    url_ok(url, pol)?;
    let ja = std::fs::symlink_metadata(destino).ok().filter(|m| m.is_file()).map(|m| m.len()).unwrap_or(0);
    if ja == tamanho && tamanho > 0 {
        progresso(tamanho, tamanho);
        return Ok(());
    }
    let inicio = if ja < tamanho { ja } else { 0 };
    let mut pedido = agente(url).get(url);
    if inicio > 0 {
        pedido = pedido.set("Range", &format!("bytes={inicio}-"));
    }
    let r = pedido.call().map_err(|e| erro_http(url, e))?;
    let retomou = inicio > 0
        && r.status() == 206
        && r.header("Content-Range").is_some_and(|c| c.starts_with(&format!("bytes {inicio}-")));
    let mut f = if retomou {
        std::fs::OpenOptions::new().append(true).open(destino)?
    } else {
        std::fs::File::create(destino)?
    };
    let mut total = if retomou { inicio } else { 0 };
    let mut leitor = r.into_reader().take(tamanho - total + 1);
    let mut buf = vec![0u8; 256 * 1024];
    progresso(total, tamanho);
    loop {
        let n = leitor.read(&mut buf).map_err(|e| Erro::novo("rede", e.to_string()))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > tamanho {
            drop(f);
            let _ = std::fs::remove_file(destino);
            return Err(Erro::novo("download_tamanho", "arquivo maior que o anunciado"));
        }
        f.write_all(&buf[..n])?;
        if !progresso(total, tamanho) {
            return Err(Erro::novo("cancelado", "download cancelado"));
        }
    }
    f.sync_all()?;
    if total != tamanho {
        // conexão caiu no meio: o pedaço fica para a próxima tentativa
        return Err(Erro::novo("rede", format!("veio {total} de {tamanho} bytes")));
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn relogio_errado_nao_vira_falta_de_internet() {
        // os textos do rustls, gerados pelos tipos dele
        for e in [rustls::CertificateError::Expired, rustls::CertificateError::NotValidYet] {
            assert_eq!(codigo_transporte(&format!("https://x: Network Error: {}", rustls::Error::InvalidCertificate(e))), "relogio");
        }
        assert_eq!(codigo_transporte(&rustls::Error::InvalidCertificate(rustls::CertificateError::UnknownIssuer).to_string()), "rede");
        assert_eq!(codigo_transporte("Dns Failed: resolve dns name"), "rede");
    }

    #[test]
    fn politica_de_url() {
        let p = Politica::PRODUCAO;
        let l = Politica::LOCAL;
        assert!(url_ok("https://github.com/x/y", p).is_ok());
        assert!(url_ok("http://github.com/x", p).is_err());
        assert!(url_ok("http://127.0.0.1:8080/x", p).is_err());
        assert!(url_ok("http://127.0.0.1:8080/x", l).is_ok());
        assert!(url_ok("http://localhost/x", l).is_ok());
        assert!(url_ok("http://evil.com/x", l).is_err());
        assert!(url_ok("http://127.0.0.1.evil.com/x", l).is_err());
        assert!(url_ok("file:///c:/x", l).is_err());
        assert!(url_ok("https://user@evil.com/", p).is_err());
        assert!(url_ok("https:// github.com", p).is_err());
    }

    #[test]
    fn lan_so_com_ip_privado() {
        let lan = Politica { permitir_local: false, permitir_lan: true };
        assert!(url_ok("http://192.168.1.10:8080/latest.json", lan).is_ok());
        assert!(url_ok("http://10.1.2.3/x", lan).is_ok());
        assert!(url_ok("http://172.16.0.1/x", lan).is_ok());
        assert!(url_ok("http://172.31.255.1/x", lan).is_ok());
        assert!(url_ok("http://172.32.0.1/x", lan).is_err());
        assert!(url_ok("http://8.8.8.8/x", lan).is_err());
        assert!(url_ok("http://192.168.1.10.evil.com/x", lan).is_err());
        assert!(url_ok("http://evil.com/x", lan).is_err());
        assert!(url_ok("http://192.168.1.1@evil.com/x", lan).is_err());
        assert!(url_ok("http://192.168.1.300/x", lan).is_err());
        assert!(url_ok("http://192.168.1.10/x", Politica::PRODUCAO).is_err());
        assert!(url_ok("http://127.0.0.1/x", lan).is_err());
    }

    #[test]
    fn resolve_relativo() {
        assert_eq!(
            resolver("https://a.b/rel/latest/download/latest.json", "build.zip"),
            "https://a.b/rel/latest/download/build.zip"
        );
        assert_eq!(resolver("https://a.b/x.json", "https://c.d/y.zip"), "https://c.d/y.zip");
    }
}

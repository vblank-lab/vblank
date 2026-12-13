//! "Fale com a gente": a mensagem que a pessoa escreve e manda, e as nossas respostas.
//!
//! - Só sai o que a pessoa escreveu e mandou: o texto, as versões e o nome da placa. O relatório da última partida vai
//!   junto só se ela marcar.
//! - O texto passa pelo `Limpador`, como o relatório: conta do Windows, nome do PC, pastas e e-mail não vão.

use crate::registro::Limpador;
use crate::{rede, relatorio, Erro, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const TIPOS: [&str; 4] = ["bom", "lento", "erro", "ideia"];
const MAXIMO: usize = 1000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mensagem {
    pub codigo: String,
    /// segundos desde 1970
    pub em: i64,
    pub tipo: String,
    pub texto: String,
    pub resposta: Option<String>,
    pub respondida: Option<i64>,
}

pub struct Pedido<'a> {
    pub instalacao: &'a str,
    pub tipo: &'a str,
    pub texto: &'a str,
    pub build: &'a str,
    pub idioma: &'a str,
    pub placa: &'a str,
    /// o relatório da última partida, se a pessoa marcou
    pub partida: Option<Value>,
}

/// O suporte mora ao lado dos relatórios: `…/v1/relatorios` e `…/v1/suporte`.
fn endereco(relatorios: &str) -> Res<String> {
    let base = relatorios.trim_end_matches('/').strip_suffix("/relatorios").ok_or_else(|| Erro::novo("interno", "endereço do serviço"))?;
    Ok(format!("{base}/suporte"))
}

pub fn montar(p: &Pedido, l: &Limpador) -> Res<Value> {
    let texto: String = p.texto.trim().chars().take(MAXIMO).collect();
    if !TIPOS.contains(&p.tipo) || texto.chars().count() < 3 || !relatorio::id_ok(p.instalacao) {
        return Err(Erro::novo("recusado", "mensagem incompleta"));
    }
    let mut v = json!({
        "formato": 1,
        "instalacao": p.instalacao,
        "tipo": p.tipo,
        "texto": texto,
        "launcher": crate::VERSAO,
        "build": p.build,
        "idioma": p.idioma,
        "placa": p.placa,
    });
    relatorio::limpar(&mut v, l);
    // limpar pode trocar uma palavra por outra maior; o servidor conta as letras como o navegador (UTF-16)
    let t = v["texto"].as_str().unwrap_or_default();
    let mut n = 0;
    let curto: String = t.chars().take_while(|c| { n += c.len_utf16(); n <= MAXIMO }).collect();
    v["texto"] = curto.into();
    if let Some(mut r) = p.partida.clone() {
        r["instalacao"] = p.instalacao.into();
        v["relatorio"] = r;
    }
    Ok(v)
}

/// Manda e devolve o código que a pessoa vê. "muitas" = passou do limite de mensagens.
pub fn enviar(p: &Pedido, l: &Limpador, url: &str, pol: rede::Politica) -> Res<String> {
    let v = montar(p, l)?;
    let r = rede::postar_json(&endereco(url)?, &v.to_string(), 4 << 10, pol).map_err(|e| if e.detalhe.ends_with(": 429") { Erro::novo("muitas", e.detalhe) } else { e })?;
    let v: Value = serde_json::from_str(&r).map_err(|e| Erro::novo("rede", e.to_string()))?;
    let c = v["codigo"].as_str().filter(|c| c.len() <= 12 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    c.map(str::to_string).ok_or_else(|| Erro::novo("rede", "resposta sem código"))
}

/// As mensagens desta instalação, da mais nova à mais velha.
pub fn respostas(id: &str, url: &str, pol: rede::Politica) -> Res<Vec<Mensagem>> {
    #[derive(Deserialize)]
    struct Volta {
        mensagens: Vec<Mensagem>,
    }
    let r = rede::postar_json(&format!("{}/respostas", endereco(url)?), &json!({ "instalacao": id }).to_string(), 256 << 10, pol)?;
    Ok(serde_json::from_str::<Volta>(&r).map_err(|e| Erro::novo("rede", e.to_string()))?.mensagens)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pedido<'a>(texto: &'a str, id: &'a str) -> Pedido<'a> {
        Pedido { instalacao: id, tipo: "lento", texto, build: "prova", idioma: "pt-BR", placa: "RTX 4060", partida: None }
    }

    #[test]
    fn so_vai_o_que_a_pessoa_escreveu_e_sem_o_nome_dela() {
        let l = Limpador::novo("Fulana", "PC-DA-FULANA");
        let id = relatorio::sortear_id();
        let v = montar(&pedido(r"  sou a Fulana, fulana@exemplo.com, jogo em D:\Meus Jogos\x.exe  ", &id), &l).unwrap();
        for ruim in ["ulana", "exemplo.com", "Meus Jogos"] {
            assert!(!v.to_string().contains(ruim), "{v}");
        }
        assert!(v.get("relatorio").is_none());
        assert!(montar(&pedido(" a ", &id), &l).is_err() && montar(&pedido("texto bom", "x"), &l).is_err());
        let longo = "😀".repeat(1500);
        assert!(montar(&pedido(&longo, &id), &l).unwrap()["texto"].as_str().unwrap().encode_utf16().count() <= MAXIMO);
        // o relatório da partida leva o número de agora, não o de quando foi guardado
        let mut p = pedido("com a partida", &id);
        p.partida = Some(json!({ "formato": 1, "instalacao": "0" }));
        assert_eq!(montar(&p, &l).unwrap()["relatorio"]["instalacao"], id);
    }

    #[test]
    fn o_endereco_sai_do_dos_relatorios() {
        assert_eq!(endereco("https://a.b/v1/relatorios/").unwrap(), "https://a.b/v1/suporte");
        assert!(endereco("https://a.b/x").is_err());
    }

    /// Rodado por `relatorios/testes/local.mjs`, com o serviço de verdade no ar neste PC.
    #[test]
    #[ignore]
    fn suporte_contra_o_servico() {
        let url = std::env::var("VBLANK_RELATORIOS_URL").unwrap();
        let pol = rede::Politica { permitir_local: true, permitir_lan: false };
        let id = "c".repeat(32);
        let l = Limpador::default();
        let texto = "Está lento no centro 初回 😀";
        let c = enviar(&pedido(texto, &id), &l, &url, pol).unwrap();
        assert!(c.starts_with("VB-"), "{c}");
        let m = respostas(&id, &url, pol).unwrap();
        assert_eq!((m.len(), m[0].texto.as_str(), m[0].resposta.as_deref()), (1, texto, None));
        // o limite por minuto vira "muitas", que tem recado próprio na tela
        let fim = (0..6).find_map(|_| enviar(&pedido(texto, &id), &l, &url, pol).err()).unwrap();
        assert_eq!(fim.codigo, "muitas");
        std::thread::sleep(std::time::Duration::from_secs(1));
        relatorio::apagar_no_servidor(&url, &id, pol).unwrap();
        assert!(respostas(&id, &url, pol).unwrap().is_empty());
    }
}

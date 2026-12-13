//! O que o launcher lembra entre execuções. Só caminhos e escolhas; nenhum dado pessoal.
//! Fica em `%LOCALAPPDATA%\vblank.lab\launcher.json` (ou em `VBLANK_HOME`, para testes).

use crate::Res;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Estado {
    #[serde(default)]
    pub raiz: Option<PathBuf>,
    /// pasta do dump quando o usuário diz "já tenho em outra pasta"
    #[serde(default)]
    pub dump_externo: Option<PathBuf>,
    #[serde(default)]
    pub idioma: Option<String>,
    #[serde(default)]
    pub perfil: Option<String>,
    /// maior serial de manifesto de build já aceito (anti-rollback)
    #[serde(default)]
    pub serial_visto: u64,
    /// o mesmo, para o canal do launcher
    #[serde(default)]
    pub serial_launcher: u64,
    /// troca a URL do manifesto (enquanto o repositório não existe, ou para espelhos)
    #[serde(default)]
    pub manifesto_url: Option<String>,
    /// as escolhas do perfil Personalizado (`personalizado::Escolhas`)
    #[serde(default)]
    pub personalizado: Option<crate::personalizado::Escolhas>,
    /// o que o launcher gravou no settings.ini do larp por último (chave, valor normalizado): o que difere disso foi a
    /// pessoa que mudou, no F10 do jogo (`f10::mudancas`)
    #[serde(default)]
    pub ini_base: std::collections::BTreeMap<String, String>,
    /// a identidade do que foi gravado (`f10::contexto`): só quando muda o launcher grava de novo
    #[serde(default)]
    pub ini_contexto: String,
    /// o que a pessoa mudou no F10 e o Personalizado guarda (chave do settings.ini, valor)
    #[serde(default)]
    pub pers_extra: std::collections::BTreeMap<String, String>,
    /// falta mostrar "Você mudou ajustes no jogo. Guardamos em Personalizado."
    #[serde(default)]
    pub guardado_aviso: bool,
    /// a pessoa desligou o menu de mods (`LARP_MOD_MENU`) nas builds que o trazem
    #[serde(default)]
    pub mod_menu_desligado: bool,
    /// a última abertura do jogo terminou com erro: a próxima liga o relatório de falhas do driver
    #[serde(default)]
    pub dred_proximo: bool,
    /// "Otimizações do motor": `None` = ligadas (padrão em toda placa); `Some(false)` = a pessoa desligou as otimizações do motor
    #[serde(default)]
    pub otimizacoes_extras: Option<bool>,
    /// a placa de vídeo da última vez que o launcher abriu ("VVVV:DDDD"), para perceber que foi trocada
    #[serde(default)]
    pub placa_vista: Option<String>,
    /// já viu (ou pulou) a apresentação do menu de mods
    #[serde(default)]
    pub menu_visto: bool,
    /// mandar relatórios: `None` = ainda não respondeu (nada sai), `Some(true)` = aceitou, `Some(false)` = não quer
    #[serde(default)]
    pub ajudar: Option<bool>,
    /// número sorteado desta instalação, criado só no aceite (`relatorio::sortear_id`)
    #[serde(default)]
    pub instalacao: Option<String>,
}

pub fn pasta_config() -> PathBuf {
    if let Some(h) = std::env::var_os("VBLANK_HOME") {
        return PathBuf::from(h);
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("vblank.lab")
}

fn arquivo() -> PathBuf {
    pasta_config().join("launcher.json")
}

impl Estado {
    pub fn carregar() -> Self {
        std::fs::read_to_string(arquivo())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Grava de forma atômica (arquivo temporário + renomear).
    pub fn salvar(&self) -> Res<()> {
        let dir = pasta_config();
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join("launcher.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, arquivo())?;
        Ok(())
    }
}

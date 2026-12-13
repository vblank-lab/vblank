//! Núcleo do launcher vblank.lab.
//!
//! Tudo aqui é independente da interface: a janela (crate `app`) só chama estas funções.
//! Regras de segurança que valem para o crate inteiro:
//! - nada é executado sem passar pela assinatura ed25519 (minisign) e pelo SHA-256;
//! - caminhos vindos de fora (zip, manifesto, files.json) passam por `caminho::relativo_seguro`;
//! - só HTTPS (HTTP apenas em 127.0.0.1/localhost e só quando o chamador libera, para testes);
//! - nenhum dado pessoal sai da máquina e não há telemetria.

pub mod assinatura;
pub mod atualizar;
pub mod caminho;
pub mod checklist;
pub mod dump;
pub mod espaco;
pub mod erro;
pub mod estado;
pub mod extrair;
pub mod f10;
pub mod hash;
pub mod idioma;
pub mod instalacao;
pub mod jogar;
pub mod manifesto;
pub mod memoria;
pub mod padroes;
pub mod pastas;
pub mod perfis;
pub mod personalizado;
pub mod rede;
pub mod sistema;

pub use erro::{insistir, Erro, Res};

/// Versão do launcher (vem do Cargo.toml do workspace).
pub const VERSAO: &str = env!("CARGO_PKG_VERSION");

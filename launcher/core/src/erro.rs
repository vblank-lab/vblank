use std::fmt;

/// Erro com um código estável (vira chave de tradução na interface: `erro.<codigo>`)
/// e um detalhe técnico que só aparece no log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Erro {
    pub codigo: &'static str,
    pub detalhe: String,
}

pub type Res<T> = Result<T, Erro>;

impl Erro {
    pub fn novo(codigo: &'static str, detalhe: impl Into<String>) -> Self {
        Self { codigo, detalhe: detalhe.into() }
    }
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.codigo, self.detalhe)
    }
}

impl std::error::Error for Erro {}

impl From<std::io::Error> for Erro {
    fn from(e: std::io::Error) -> Self {
        Erro::novo(codigo_io(&e), e.to_string())
    }
}

/// O que a pessoa precisa saber sobre um erro do Windows ao mexer em arquivos.
fn codigo_io(e: &std::io::Error) -> &'static str {
    match e.raw_os_error() {
        Some(39 | 112) => "disco_cheio",      // ERROR_HANDLE_DISK_FULL, ERROR_DISK_FULL
        Some(5 | 19) => "sem_permissao",      // ACCESS_DENIED, WRITE_PROTECT
        Some(32 | 33) => "arquivo_preso",     // SHARING_VIOLATION, LOCK_VIOLATION
        Some(225 | 226) => "antivirus",       // VIRUS_INFECTED, VIRUS_DELETED
        _ => "disco",
    }
}

/// Repete uma operação de arquivo enquanto outro programa (quase sempre o antivírus, conferindo um
/// arquivo novo) o segura: até ~6 s se estiver em uso, ~2 s se for acesso negado.
pub fn insistir<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let inicio = std::time::Instant::now();
    loop {
        let e = match f() {
            Ok(v) => return Ok(v),
            Err(e) => e,
        };
        let limite = match e.raw_os_error() {
            Some(32 | 33) => 6000,
            Some(5) => 2000,
            _ => return Err(e),
        };
        if inicio.elapsed().as_millis() >= limite {
            return Err(e);
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn erros_do_windows_viram_codigos_que_a_pessoa_entende() {
        for (n, c) in [(112, "disco_cheio"), (39, "disco_cheio"), (5, "sem_permissao"), (32, "arquivo_preso"), (225, "antivirus"), (2, "disco")] {
            assert_eq!(Erro::from(std::io::Error::from_raw_os_error(n)).codigo, c, "{n}");
        }
    }
}

impl From<serde_json::Error> for Erro {
    fn from(e: serde_json::Error) -> Self {
        Erro::novo("formato", e.to_string())
    }
}

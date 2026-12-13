//! Memória "comprometida" do Windows: o que os programas podem pedir ao todo é a RAM mais o arquivo de paginação
//! (o CommitLimit). Se o jogo pedir mais do que sobra, o Windows nega e o jogo fecha, mesmo com RAM livre.
//! Só LÊ (GetPerformanceInfo e o registro); nunca altera nada no Windows.
//!
//! De onde saem os números (medições nossas e informadas, não inventadas):
//! - `JOGO_GB = 19`: o jogo chegou a 18-19 GB de memória privada no PC1 (larp 1.3.0; `estudo\bancada-fps-pc1.md:20`),
//!   e a 16,9 GB na 1.3.1-rc.2 (`:64`). Memória privada é o que o Windows soma no commit, por isso serve de medida.
//! - `PREPARO_EXTRA_GB = 12`: no preparo dos efeitos (shaders) a compilação com 12 trabalhadores usou 11,5 GB privados
//!   num PC de 32 GB (`estudo\cache-shaders-e-build.md:94`, número do código do larp, INFORMADO por eles: não medimos
//!   o pico de commit no preparo). Com a primeira vez o jogo pode pedir até 19 + 12 = 31 GB.
//! - O limite de commit nunca bloqueia o Jogar: só avisa. Paginação "gerenciada pelo Windows" cresce sozinha, então
//!   não é motivo de alarme (a ronda de 12/12, item P7, viu o mesmo risco no AURA: pausa os trabalhadores abaixo de
//!   2 GiB de commit livre).

/// Memória que o jogo pediu no PC1, em GB (arredondada para cima do que medimos: 18-19).
pub const JOGO_GB: u64 = 19;
/// A mais, só no preparo dos efeitos (12 trabalhadores de compilação).
pub const PREPARO_EXTRA_GB: u64 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paginacao {
    /// o Windows decide o tamanho e aumenta quando precisa
    Gerenciada,
    /// tamanho escolhido pela pessoa (fixo ou com faixa)
    Fixa,
    /// sem arquivo de paginação
    Desligada,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memoria {
    /// CommitLimit: RAM mais paginação atual, em MB
    pub limite_mb: u64,
    /// CommitTotal: quanto os programas já comprometeram, em MB
    pub em_uso_mb: u64,
    pub paginacao: Paginacao,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Risco {
    pub livre_gb: u64,
    pub precisa_gb: u64,
    pub desligada: bool,
}

/// Há risco real? Só quando a paginação NÃO é do Windows e o que sobra do limite é menor que o que o jogo pede.
/// `None` = sem risco (ou sem como saber). `preparo` = o preparo dos efeitos ainda vai acontecer.
pub fn risco(m: Option<Memoria>, preparo: bool) -> Option<Risco> {
    let m = m?;
    if m.paginacao == Paginacao::Gerenciada {
        return None;
    }
    let livre_gb = m.limite_mb.saturating_sub(m.em_uso_mb) / 1024;
    let precisa_gb = JOGO_GB + if preparo { PREPARO_EXTRA_GB } else { 0 };
    (livre_gb < precisa_gb).then_some(Risco { livre_gb, precisa_gb, desligada: m.paginacao == Paginacao::Desligada })
}

/// Lê as linhas de `PagingFiles` (registro) e diz como a paginação está configurada.
/// "?:\pagefile.sys" ou "C:\pagefile.sys 0 0" = o Windows gerencia; "C:\pagefile.sys 4096 4096" = tamanho da pessoa;
/// nenhuma linha = desligada.
pub fn paginacao_das_linhas(linhas: &[String]) -> Paginacao {
    let linhas: Vec<&str> = linhas.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    if linhas.is_empty() {
        return Paginacao::Desligada;
    }
    let gerenciada = |l: &&str| {
        let mut p = l.split_whitespace();
        let caminho = p.next().unwrap_or("");
        let nums: Vec<&str> = p.collect();
        caminho.starts_with("?:") || (!nums.is_empty() && nums.iter().all(|n| *n == "0"))
    };
    if linhas.iter().any(gerenciada) {
        Paginacao::Gerenciada
    } else {
        Paginacao::Fixa
    }
}

#[cfg(windows)]
pub fn ler() -> Option<Memoria> {
    use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    let mut p = PERFORMANCE_INFORMATION { cb: std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
    unsafe { GetPerformanceInfo(&mut p, p.cb) }.ok()?;
    let pagina = p.PageSize as u64;
    if pagina == 0 || p.CommitLimit == 0 {
        return None;
    }
    let mb = |paginas: usize| (paginas as u64 * pagina) >> 20;
    Some(Memoria { limite_mb: mb(p.CommitLimit), em_uso_mb: mb(p.CommitTotal), paginacao: paginacao_do_windows()? })
}

#[cfg(windows)]
fn paginacao_do_windows() -> Option<Paginacao> {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_MULTI_SZ, RRF_RT_REG_SZ};
    let chave = w!("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management");
    let valor = w!("PagingFiles");
    // o normal é REG_MULTI_SZ, mas há Windows em que o valor está como texto simples (visto num notebook de fábrica)
    let tipos = RRF_RT_REG_MULTI_SZ | RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
    let mut bytes = 0u32;
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, chave, valor, tipos, None, None, Some(&mut bytes)) }.ok().ok()?;
    let mut buf = vec![0u16; (bytes as usize).div_ceil(2) + 1];
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, chave, valor, tipos, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut bytes)) }.ok().ok()?;
    let usados = (bytes as usize / 2).min(buf.len());
    let linhas: Vec<String> = buf[..usados].split(|c| *c == 0).map(String::from_utf16_lossy).collect();
    Some(paginacao_das_linhas(&linhas))
}

#[cfg(not(windows))]
pub fn ler() -> Option<Memoria> {
    None
}

#[cfg(test)]
mod testes {
    use super::*;

    fn m(limite_gb: u64, em_uso_gb: u64, p: Paginacao) -> Option<Memoria> {
        Some(Memoria { limite_mb: limite_gb * 1024, em_uso_mb: em_uso_gb * 1024, paginacao: p })
    }

    #[test]
    fn pc_de_16_gb_com_paginacao_gerenciada_nao_avisa() {
        // 16 GB de RAM e a paginação ainda pequena (o Windows aumenta sozinho): limite 24, em uso 7
        assert_eq!(risco(m(24, 7, Paginacao::Gerenciada), true), None);
        assert_eq!(risco(m(24, 7, Paginacao::Gerenciada), false), None);
    }

    #[test]
    fn trinta_e_dois_mais_cinco_fixos_avisa_no_preparo_mas_nao_depois() {
        // 37 GB de limite, 8 em uso: sobram 29. O preparo pode pedir 31; o jogo sozinho pede 19.
        let r = risco(m(37, 8, Paginacao::Fixa), true).unwrap();
        assert_eq!((r.livre_gb, r.precisa_gb, r.desligada), (29, 31, false));
        assert_eq!(risco(m(37, 8, Paginacao::Fixa), false), None);
    }

    #[test]
    fn paginacao_desligada_avisa_e_diz_que_esta_desligada() {
        // 16 GB de RAM sem paginação: limite 16, em uso 6
        let r = risco(m(16, 6, Paginacao::Desligada), false).unwrap();
        assert_eq!((r.livre_gb, r.precisa_gb, r.desligada), (10, 19, true));
    }

    #[test]
    fn folga_grande_nao_avisa_mesmo_fixa() {
        // o PC1: 16 GB de RAM e 40 GB de paginação fixa
        assert_eq!(risco(m(56, 6, Paginacao::Fixa), true), None);
    }

    #[test]
    fn leitura_que_falha_nao_avisa_e_nao_quebra() {
        assert_eq!(risco(None, true), None);
        assert_eq!(risco(None, false), None);
    }

    #[test]
    fn uso_maior_que_o_limite_nao_estoura_a_conta() {
        let r = risco(m(10, 12, Paginacao::Fixa), false).unwrap();
        assert_eq!(r.livre_gb, 0);
    }

    /// Leitura de verdade neste PC (só lê). Se o Windows negar, `None` é aceito: o aviso simplesmente não aparece.
    #[test]
    fn le_o_windows_de_verdade() {
        let m = ler();
        eprintln!("memória lida: {m:?}; risco no preparo: {:?}; sem preparo: {:?}", risco(m, true), risco(m, false));
        if let Some(m) = m {
            assert!(m.limite_mb >= 1024 && m.em_uso_mb > 0 && m.em_uso_mb <= m.limite_mb + 1024);
        }
    }

    #[test]
    fn linhas_do_registro() {
        let l = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(paginacao_das_linhas(&l(&["?:\\pagefile.sys"])), Paginacao::Gerenciada);
        assert_eq!(paginacao_das_linhas(&l(&["C:\\pagefile.sys 0 0"])), Paginacao::Gerenciada);
        assert_eq!(paginacao_das_linhas(&l(&["C:\\pagefile.sys 5120 5120"])), Paginacao::Fixa);
        assert_eq!(paginacao_das_linhas(&l(&["D:\\pagefile.sys 4096 40960"])), Paginacao::Fixa);
        assert_eq!(paginacao_das_linhas(&l(&[])), Paginacao::Desligada);
        assert_eq!(paginacao_das_linhas(&l(&["", " "])), Paginacao::Desligada);
    }
}

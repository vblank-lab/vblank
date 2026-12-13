//! Monta e inicia o jogo como o `launch-lab.ps1`/`launch.ps1` do larp faz:
//!   <build>\bin\larp.exe run "<dump>\game_scarlett_master.exe" --execute --console series-s -- -skipToIIS
//! com as pastas de cache/dados apontando para a pasta do vblank.lab e as variáveis do perfil.

use crate::assinatura::Chaves;
use crate::caminho::relativo_seguro;
use crate::instalacao::conferir_build;
use crate::perfis::Perfis;
use crate::personalizado::Aplicado;
use crate::{Erro, Res};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Pedido<'a> {
    pub build: &'a Path,
    pub jogo_exe: &'a Path,
    pub raiz: &'a Path,
    pub perfil: &'a str,
    pub fsr4: bool,
    /// a placa e os arquivos da NVIDIA que existem: o padrão do upscaler vem daí (`padroes`); `None` = só `fsr4`
    pub hw: Option<&'a crate::personalizado::Hardware>,
    pub threads: usize,
    /// RAM instalada em MB (`None`: não deu para ler)
    pub ram_mb: Option<u64>,
    /// fabricante da placa (código PCI; 0: desconhecida)
    pub fabricante: u32,
    pub vram_mb: u64,
    /// rodada de aquecimento (`LARP_PRELOAD=1`): o larp monta os shaders que rodadas anteriores
    /// listaram, grava no cache e sai sozinho antes de qualquer entrada
    pub aquecer: bool,
    /// a build traz o menu de mods e a pessoa não o desligou: `LARP_MOD_MENU=1` (o menu fica fechado até ela abrir)
    pub mod_menu: bool,
    /// a abertura anterior terminou com erro: liga o relatório de falhas do driver (`LARP_D3D12_DRED=1`) para o relatório servir
    pub dred: bool,
}

/// O relatório de falhas do driver na próxima abertura: só depois de um fechamento com erro; uma sessão que terminou
/// bem desliga.
pub fn dred_depois(codigo_de_saida: i32) -> bool {
    codigo_de_saida != 0
}

/// O que fazer com o cache de shaders antes de jogar (`<raiz>\cache`, um só para todas as builds:
/// o próprio larp separa o que muda de uma build ou configuração para outra).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Aquecimento {
    /// já aquecido para esta build e perfil
    Pronto,
    /// há a lista de pipelines de rodadas anteriores: roda o aquecimento (com o perfil escolhido) e depois o jogo
    Aquecer,
    /// primeira vez de todas: não há lista; o próprio jogo monta os shaders ao abrir (barra no topo da tela)
    PrimeiraVez,
}

const MARCAS: &str = ".vblank-aquecido";
/// a placa e o driver do último preparo concluído, de qualquer build e perfil
const ULTIMO: &str = "ultimo";

/// Por que a próxima partida vai preparar shaders, para a tela dizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Motivo {
    /// já pronto, ou build/perfil novo na mesma placa: nada a explicar
    #[serde(rename = "")]
    Nenhum,
    Primeira,
    Continua,
    /// o driver mudou: o larp guarda cada pipeline numa pasta da placa e do driver, e refaz todos
    Driver,
    Placa,
    /// outra conta do Windows, ou o launcher aberto como administrador (ou sem ser): o cache de shaders do driver da AMD/NVIDIA
    /// fica por conta e por nível de permissão, então o que foi feito em uma não vale na outra
    Conta,
}

/// "ok" e, na linha de baixo, a placa e o driver (`Gpu::marca`). Os launchers antigos gravavam só o "ok".
fn gravar_marca(m: &Path, placa: &str) -> Res<()> {
    std::fs::create_dir_all(m.parent().unwrap())?;
    std::fs::write(m, format!("ok\n{placa}"))?;
    Ok(())
}

fn placa_da_marca(m: &Path) -> Option<String> {
    let t = std::fs::read_to_string(m).ok()?;
    t.lines().nth(1).map(str::trim).filter(|p| !p.is_empty()).map(str::to_string)
}

/// Junta a conta/permissão de agora à marca da placa (sem placa lida a marca segue vazia).
pub fn com_contexto(placa: &str, contexto: &str) -> String {
    if placa.is_empty() || contexto.is_empty() { placa.to_string() } else { format!("{placa}|{contexto}") }
}

/// A placa ou o driver de agora são outros? Sem um dos dois lados não dá para dizer, e nada muda.
///
/// A marca é `<placa> <driver>` e, depois de `|`, a conta e a permissão (`sistema::contexto`). Marca sem a parte da conta
/// (launcher antigo) ou leitura sem ela: não dá para dizer, nada muda.
fn mudou(antes: Option<&str>, agora: &str) -> Option<Motivo> {
    let (antes, ctx_antes) = antes?.split_once('|').map_or((antes?, None), |(a, c)| (a, Some(c)));
    let (agora, ctx_agora) = agora.split_once('|').map_or((agora, None), |(a, c)| (a, Some(c)));
    let (a, da) = antes.split_once(' ')?;
    let (b, db) = agora.split_once(' ')?;
    if a != b {
        Some(Motivo::Placa)
    } else if da != db {
        Some(Motivo::Driver)
    } else {
        match (ctx_antes, ctx_agora) {
            (Some(x), Some(y)) if x != y => Some(Motivo::Conta),
            _ => None,
        }
    }
}

fn marca(raiz: &Path, versao_build: &str, perfil: &str) -> PathBuf {
    let limpa = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() || ".-_".contains(c) { c } else { '_' }).collect::<String>();
    raiz.join("cache").join(MARCAS).join(format!("{}__{}", limpa(versao_build), limpa(perfil)))
}

/// Há `created-pipelines.bin` (a lista que o larp grava ao jogar) em algum lugar do cache?
pub fn tem_lista(cache: &Path) -> bool {
    fn busca(d: &Path, nivel: u32) -> bool {
        // olha o arquivo direto antes de descer: o cache cheio tem dezenas de milhares de arquivos
        if std::fs::symlink_metadata(d.join("created-pipelines.bin")).is_ok_and(|m| m.is_file() && m.len() > 0) {
            return true;
        }
        let Ok(rd) = std::fs::read_dir(d) else { return false };
        for e in rd.flatten() {
            if !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
            if m.is_dir() && !crate::caminho::e_link(&m) && nivel < 3 && busca(&e.path(), nivel + 1) {
                return true;
            }
        }
        false
    }
    busca(cache, 0)
}

/// `placa`: a placa e o driver de agora (`Gpu::marca`; vazio: não deu para ler).
pub fn aquecimento(raiz: &Path, versao_build: &str, perfil: &str, placa: &str) -> Aquecimento {
    let m = marca(raiz, versao_build, perfil);
    if m.is_file() && mudou(placa_da_marca(&m).as_deref(), placa).is_none() {
        Aquecimento::Pronto
    } else if tem_lista(&raiz.join("cache")) {
        Aquecimento::Aquecer
    } else {
        Aquecimento::PrimeiraVez
    }
}

/// Grava que esta build + perfil já tem os shaders prontos (depois de um aquecimento ou de uma
/// partida que terminou bem).
pub fn marcar_aquecido(raiz: &Path, versao_build: &str, perfil: &str, placa: &str) -> Res<()> {
    let m = marca(raiz, versao_build, perfil);
    gravar_marca(&m, placa)?;
    if !placa.is_empty() {
        gravar_marca(&m.with_file_name(ULTIMO), placa)?;
    }
    let _ = std::fs::remove_file(marca_parcial(raiz, versao_build, perfil)); // não há mais o que continuar
    Ok(())
}

fn marca_parcial(raiz: &Path, versao_build: &str, perfil: &str) -> PathBuf {
    let mut m = marca(raiz, versao_build, perfil).into_os_string();
    m.push(".parcial");
    m.into()
}

/// O preparo desta build e perfil começou. Se ele não terminar, a próxima abertura sabe que continua.
pub fn marcar_comeco(raiz: &Path, versao_build: &str, perfil: &str, placa: &str) -> Res<()> {
    gravar_marca(&marca_parcial(raiz, versao_build, perfil), placa)
}

/// O que dizer antes do preparo. "Continua" só quando um preparo com esta mesma placa e driver parou no meio:
/// o larp grava cada pipeline pronto num arquivo só dele (`blobs.rs`) e a lista deles a cada 20 s no máximo
/// (`created.rs`), e o que foi feito com outro driver não serve.
pub fn motivo(raiz: &Path, versao_build: &str, perfil: &str, placa: &str) -> Motivo {
    match aquecimento(raiz, versao_build, perfil, placa) {
        Aquecimento::Pronto => return Motivo::Nenhum,
        Aquecimento::PrimeiraVez => return Motivo::Primeira,
        Aquecimento::Aquecer => {}
    }
    let parcial = marca_parcial(raiz, versao_build, perfil);
    if parcial.is_file() && mudou(placa_da_marca(&parcial).as_deref(), placa).is_none() {
        return Motivo::Continua;
    }
    let m = marca(raiz, versao_build, perfil);
    let antes = placa_da_marca(&m).or_else(|| placa_da_marca(&m.with_file_name(ULTIMO)));
    mudou(antes.as_deref(), placa).unwrap_or(Motivo::Nenhum)
}

/// O log desta rodada mostra o preparo até o fim? Fechar no meio também sai com código 0.
/// Uma build que não conta nada no log vale como completa.
pub fn preparo_completo(log: &Path, aquecer: bool) -> bool {
    let mut l = LeitorLog::novo(log.to_path_buf());
    let mut contou = false;
    loop {
        let antes = l.pos;
        for p in l.ler().into_iter().filter(|p| *p != PassoShaders::CacheFrio) {
            contou = true;
            if p == PassoShaders::Gravados || (!aquecer && p == PassoShaders::Montados) {
                return true;
            }
        }
        if l.pos == antes {
            return !contou;
        }
    }
}

/// Passo da montagem de shaders, lido do que o larp escreve no log (nada é estimado aqui).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "fase", rename_all = "snake_case")]
pub enum PassoShaders {
    /// a lista entrou na fila: total conhecido
    Fila { total: u64 },
    /// contagem no meio do caminho (só em builds com o patch `progresso-shaders`). `pct`: o quanto já foi pelo
    /// custo real de cada um (`done_pct`, patch 404); pela contagem, a primeira vez fica 14 minutos entre 4 e 9%
    Montando {
        feito: u64,
        total: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        pct: Option<u64>,
        /// segundos que faltam, pela conta do próprio jogo (`eta_s`, patches 851 e 890): é o número que aparece no
        /// quadro de dentro do jogo, então os dois dizem sempre a mesma coisa. Sem ele (ou `-1`), ainda não se sabe
        #[serde(skip_serializing_if = "Option::is_none")]
        resta: Option<u64>,
    },
    /// os arquivos do larp estão no disco, mas o driver perdeu o cache dele (limpo, por exemplo): ele compila
    /// tudo de novo (patch 405; sai uma vez só, e só o `cold=true` interessa)
    CacheFrio,
    /// todos montados; no aquecimento, falta gravar no disco
    Montados,
    /// aquecimento gravado: o larp vai fechar
    Gravados,
}

/// Interpreta uma linha do log do larp (com ou sem cores ANSI).
pub fn passo_shaders(linha: &str) -> Option<PassoShaders> {
    if !linha.contains("pipelines: ") {
        return None;
    }
    let limpa = sem_cores(linha);
    let campo = |nome: &str| -> Option<u64> { limpa.split_whitespace().find_map(|p| p.strip_prefix(nome)?.strip_prefix('=')?.parse().ok()) };
    if limpa.contains("pipelines: being made") {
        let (feito, total) = (campo("made")?, campo("of")?);
        (total > 0).then_some(PassoShaders::Montando { feito: feito.min(total), total, pct: campo("done_pct").filter(|p| *p <= 100), resta: campo("eta_s") })
    } else if limpa.contains("creations in earlier runs are queued") {
        campo("queued").filter(|n| *n > 0).map(|total| PassoShaders::Fila { total })
    } else if limpa.contains("pipelines: whether the driver's own cache has") {
        limpa.split_whitespace().any(|p| p == "cold=true").then_some(PassoShaders::CacheFrio)
    } else if limpa.contains("pipelines: every queued one is made") {
        Some(PassoShaders::Montados)
    } else if limpa.contains("pipelines: preload done") {
        Some(PassoShaders::Gravados)
    } else {
        None
    }
}

/// A placa em que o larp abriu, pela linha `host device: selected high-performance adapter` do log dele.
pub fn placa_do_log(arquivo: &Path) -> Option<String> {
    use std::io::Read;
    let mut b = Vec::new();
    // sai logo no começo: 4 MB bastam, e o log de uma partida pode passar muito disso
    std::fs::File::open(arquivo).ok()?.take(4 << 20).read_to_end(&mut b).ok()?;
    let t = String::from_utf8_lossy(&b);
    // só linhas inteiras: a última pode estar sendo escrita
    t.split_inclusive('\n').filter(|l| l.ends_with('\n')).find_map(|l| {
        let l = sem_cores(l.split_once("host device: selected high-performance adapter")?.1);
        let (nome, _) = l.split_once("adapter=")?.1.rsplit_once(" vendor=")?;
        Some(nome.trim().to_string()).filter(|n| !n.is_empty())
    })
}

/// Últimas linhas do log de uma rodada, sem cores: é o que aparece em Detalhes quando o jogo fecha com erro.
pub fn fim_do_log(arquivo: &Path, linhas: usize) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(arquivo) else { return vec![] };
    let n = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut b = Vec::new();
    if f.seek(SeekFrom::Start(n.saturating_sub(32 * 1024))).is_err() || f.read_to_end(&mut b).is_err() {
        return vec![];
    }
    let t = String::from_utf8_lossy(&b).to_string();
    let v: Vec<String> = t.lines().map(|l| sem_cores(l).chars().take(400).collect::<String>()).filter(|l| !l.trim().is_empty()).collect();
    v[v.len().saturating_sub(linhas)..].to_vec()
}

/// Tira as cores do terminal (ESC [ ... m) que o larp escreve mesmo quando o log vai para arquivo.
pub(crate) fn sem_cores(linha: &str) -> String {
    let mut limpa = String::with_capacity(linha.len());
    let mut it = linha.chars();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            for d in it.by_ref() {
                if d == 'm' {
                    break;
                }
            }
        } else {
            limpa.push(c);
        }
    }
    limpa
}

/// Acompanha um log que está sendo escrito e devolve os passos novos a cada chamada.
pub struct LeitorLog {
    arquivo: PathBuf,
    pos: u64,
    resto: Vec<u8>,
}

impl LeitorLog {
    pub fn novo(arquivo: PathBuf) -> Self {
        LeitorLog { arquivo, pos: 0, resto: Vec::new() }
    }

    pub fn ler(&mut self) -> Vec<PassoShaders> {
        use std::io::{Read, Seek, SeekFrom};
        let Ok(mut f) = std::fs::File::open(&self.arquivo) else { return vec![] };
        let mut novo = Vec::new();
        if f.seek(SeekFrom::Start(self.pos)).is_err() || f.take(4 << 20).read_to_end(&mut novo).is_err() {
            return vec![];
        }
        self.pos += novo.len() as u64;
        self.resto.extend(novo);
        let Some(fim) = self.resto.iter().rposition(|b| *b == b'\n') else {
            if self.resto.len() > 1 << 20 {
                self.resto.clear(); // linha absurda: não guarda
            }
            return vec![];
        };
        let completas: Vec<u8> = self.resto.drain(..=fim).collect();
        String::from_utf8_lossy(&completas).lines().filter_map(passo_shaders).collect()
    }
}

/// Log desta rodada (`iniciar` escreve nele a saída do larp).
pub fn arquivo_log(raiz: &Path, aquecer: bool, carimbo: &str) -> PathBuf {
    raiz.join("logs").join(format!("{}-{carimbo}.log", if aquecer { "aquecer" } else { "jogo" }))
}

#[derive(Debug, Clone)]
pub struct Plano {
    pub programa: PathBuf,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub pasta: PathBuf,
    pub log: PathBuf,
}

/// Quantas threads montam shaders (mínimo e máximo). Um limite para o preparo, antes de abrir o jogo, e outro
/// para quando o jogo está aberto. Na primeira vez de todas o preparo é dentro do jogo: vale o segundo.
const THREADS_PREPARO: (usize, usize) = (2, 12);
const THREADS_JOGO: (usize, usize) = (2, 12);
/// O compilador de shaders do driver da AMD cai com carga demais (larp #208). Placa que não reconhecemos
/// também fica neste teto.
const TETO_AMD: usize = 8;

/// Cada thread que monta shaders usa de 400 a 600 MB; com pouca RAM o Windows iria para o disco.
fn teto_ram(ram_mb: Option<u64>) -> usize {
    match ram_mb.map(|mb| mb.div_ceil(1024)) {
        None | Some(..=10) => 4,
        Some(..=14) => 8,
        Some(_) => 12,
    }
}

fn threads_de(p: &Pedido) -> usize {
    use crate::sistema::{INTEL, NVIDIA};
    let (min, max) = if p.aquecer { THREADS_PREPARO } else { THREADS_JOGO };
    let placa = if matches!(p.fabricante, NVIDIA | INTEL) { usize::MAX } else { TETO_AMD };
    p.threads.min(teto_ram(p.ram_mb)).min(placa).clamp(min, max)
}

/// Monta o plano de execução sem rodar nada (testável).
pub fn planejar(p: &Pedido, perfis: &Perfis, carimbo: &str) -> Res<Plano> {
    planejar_com(p, perfis, carimbo, None)
}

/// Como `planejar`; com `pers` (perfil Personalizado) o ambiente e o console são os dele, e o resto é igual.
pub fn planejar_com(p: &Pedido, perfis: &Perfis, carimbo: &str, pers: Option<&Aplicado>) -> Res<Plano> {
    let programa = p.build.join(relativo_seguro(&perfis.lancamento.exe)?);
    // o cache de shaders do driver da AMD parece ir pelo nome do programa: com outro nome, tudo é refeito
    if programa.file_name().is_none_or(|n| n != "larp.exe") {
        return Err(Erro::novo("build_corrompida", "o programa da build tem de se chamar larp.exe"));
    }
    let jogo = p.jogo_exe.to_string_lossy().to_string();
    let mut args: Vec<String> = perfis
        .lancamento
        .args_para(p.vram_mb)
        .into_iter()
        .map(|a| if a == "{jogo_exe}" { jogo.clone() } else { a })
        .collect();
    if let Some(a) = pers {
        // o console do Personalizado troca o valor que vem depois de `--console`
        if let Some(i) = args.iter().position(|x| x == "--console") {
            if let Some(v) = args.get_mut(i + 1) {
                *v = a.console.clone();
            }
        }
    }
    // o que tem linha no F10 do jogo vai para o settings.ini (`ini_desejado`), nunca para o ambiente: com a variável
    // no ambiente o larp trava a linha
    let (mut env, _) = crate::f10::dividir(&env_bruto(p.perfil, p.fsr4, p.hw, perfis, pers)?);
    let bin = programa.parent().unwrap_or(p.build).to_path_buf();
    let s = |x: PathBuf| x.to_string_lossy().to_string();
    if p.mod_menu {
        env.insert("LARP_MOD_MENU".into(), "1".into());
    }
    if p.dred {
        env.insert("LARP_D3D12_DRED".into(), "1".into());
    }
    env.insert("LARP_CACHE_DIR".into(), s(p.raiz.join("cache")));
    env.insert("LARP_DATA_DIR".into(), s(p.raiz.join("saves")));
    env.insert("LARP_DLSS_PATH".into(), s(bin.join("dlss")));
    env.insert("LARP_FSR_PATH".into(), s(bin.join("fsr")));
    env.insert("LARP_PRELOAD_THREADS".into(), threads_de(p).to_string());
    if p.aquecer {
        env.insert("LARP_PRELOAD".into(), "1".into());
    }
    let log = arquivo_log(p.raiz, p.aquecer, carimbo);
    Ok(Plano { programa, args, env, pasta: p.build.to_path_buf(), log })
}

/// O ambiente do perfil antes de separar o que vai para o `settings.ini`.
pub fn env_bruto(perfil: &str, fsr4: bool, hw: Option<&crate::personalizado::Hardware>, perfis: &Perfis, pers: Option<&Aplicado>) -> Res<BTreeMap<String, String>> {
    match pers {
        Some(a) => Ok(a.env.clone()),
        None => match hw {
            Some(hw) => crate::padroes::env_base(perfis, perfil, hw),
            None => perfis.env_de(perfil, fsr4),
        },
    }
}

/// As linhas do `settings.ini` que o launcher quer: o que o perfil manda e tem linha no F10, a geração de quadros
/// inicial do Personalizado, e por cima o que a pessoa guardou nas opções avançadas (`extra`).
pub fn ini_desejado(
    perfil: &str,
    fsr4: bool,
    hw: Option<&crate::personalizado::Hardware>,
    perfis: &Perfis,
    pers: Option<&Aplicado>,
    extra: &BTreeMap<String, String>,
) -> Res<BTreeMap<String, String>> {
    let (_, mut ini) = crate::f10::dividir(&env_bruto(perfil, fsr4, hw, perfis, pers)?);
    if let Some(a) = pers {
        for (k, v) in &a.ini {
            ini.insert((*k).to_string(), v.clone());
        }
        for (k, v) in extra {
            ini.insert(k.clone(), v.clone());
        }
    }
    Ok(ini)
}

/// Reconfere a build (assinatura + SHA-256 de cada arquivo) e só então inicia.
pub fn iniciar(p: &Pedido, chaves: &Chaves, carimbo: &str) -> Res<std::process::Child> {
    iniciar_com(p, chaves, carimbo, None)
}

/// Como `iniciar`; `pers` é o que o perfil Personalizado montou (ver `personalizado::aplicar`).
pub fn iniciar_com(p: &Pedido, chaves: &Chaves, carimbo: &str, pers: Option<&Aplicado>) -> Res<std::process::Child> {
    conferir_build(p.build, chaves)?;
    let txt = std::fs::read_to_string(p.build.join("perfis.json"))
        .map_err(|_| Erro::novo("build_corrompida", "sem perfis.json"))?;
    let perfis = Perfis::de_texto(&txt)?;
    let plano = planejar_com(p, &perfis, carimbo, pers)?;
    if !plano.programa.is_file() {
        return Err(Erro::novo("build_corrompida", "sem larp.exe"));
    }
    if !p.jogo_exe.is_file() {
        return Err(Erro::novo("dump_ausente", "sem exe do jogo"));
    }
    for d in ["cache", "saves", "logs"] {
        std::fs::create_dir_all(p.raiz.join(d))?;
    }
    podar_logs(&p.raiz.join("logs"), 10);
    let saida = std::fs::File::create(&plano.log)?;
    let erro = saida.try_clone()?;
    let mut c = Command::new(&plano.programa);
    c.args(&plano.args).current_dir(&plano.pasta).stdin(Stdio::null()).stdout(saida).stderr(erro);
    // limpa qualquer LARP_/GELLHORN_ herdado (como o launch.ps1 oficial) e põe só os do perfil
    for (k, _) in std::env::vars_os() {
        let k = k.to_string_lossy().to_string();
        if k.starts_with("LARP_") || k.starts_with("GELLHORN_") {
            c.env_remove(&k);
        }
    }
    c.envs(&plano.env);
    // Só na compilação de teste (nunca no exe publicado): VBLANK_DEV_ENV="CHAVE=valor;CHAVE=valor" por cima do perfil.
    #[cfg(feature = "dev")]
    if let Ok(x) = std::env::var("VBLANK_DEV_ENV") {
        c.envs(x.split([';', '|']).filter_map(|p| p.split_once('=')));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c.spawn().map_err(|e| {
        // negado, "contém vírus" ou barrado por política: o Windows ou o antivírus não deixou abrir
        let codigo = if matches!(e.raw_os_error(), Some(5 | 225 | 226 | 1260 | 4551)) { "antivirus" } else { "iniciar" };
        Erro::novo(codigo, e.to_string())
    })
}

/// Mantém só os `n` logs de jogo mais novos.
fn podar_logs(dir: &Path, n: usize) {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("jogo-") || n.starts_with("aquecer-")
        })
        .map(|e| e.path())
        .collect();
    v.sort();
    while v.len() >= n {
        let _ = std::fs::remove_file(v.remove(0));
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_os_passos_dos_shaders_do_log_do_larp() {
        // linhas reais de um log da bancada (cores incluídas) e a do patch de progresso
        let fila = "2026-12-11T15:45:41Z  \u{1b}[32mINFO\u{1b}[0m larp_gpu::pipeline::make: pipelines: those of the title's creations in earlier runs are queued \u{1b}[3mlisted\u{1b}[0m\u{1b}[2m=\u{1b}[0m83510 \u{1b}[3mqueued\u{1b}[0m\u{1b}[2m=\u{1b}[0m83510 ms=1478";
        assert_eq!(passo_shaders(fila), Some(PassoShaders::Fila { total: 83510 }));
        assert_eq!(passo_shaders("INFO x: pipelines: being made made=12 of=100"), Some(PassoShaders::Montando { feito: 12, total: 100, pct: None, resta: None }));
        // os dois formatos: com e sem o custo real; valor estranho volta para a contagem
        let pct = |s: &str| match passo_shaders(&format!("INFO x: pipelines: being made made=12 of=100{s}")) {
            Some(PassoShaders::Montando { feito: 12, total: 100, pct, .. }) => pct,
            outro => panic!("{outro:?}"),
        };
        assert_eq!((pct(" done_pct=0"), pct(" done_pct=37"), pct(" done_pct=100")), (Some(0), Some(37), Some(100)));
        assert_eq!((pct(" done_pct=101"), pct(" done_pct=-1"), pct(" done_pct=4.5"), pct(" done_pct="), pct("")), (None, None, None, None, None));
        // o tempo que falta é o do jogo; -1 quer dizer "ainda não sei"
        let resta = |s: &str| match passo_shaders(&format!("INFO x: pipelines: being made made=12 of=100 done_pct=4{s}")) {
            Some(PassoShaders::Montando { resta, .. }) => resta,
            outro => panic!("{outro:?}"),
        };
        assert_eq!((resta(" eta_s=241"), resta(" eta_s=-1"), resta("")), (Some(241), None, None));
        assert_eq!(passo_shaders("INFO x: pipelines: the world waits for its own made=1 of=9 done_pct=11"), None);
        assert_eq!(passo_shaders("INFO x: pipelines: being made made=0 of=0"), None);
        // patch 405, com as cores do tracing e os campos na ordem de `make/cold.rs`
        let frio = |v: &str| format!("\x1b[2m2026-12-12T11:45:58.309470Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mlarp_gpu::pipeline::make::cold\x1b[0m\x1b[2m:\x1b[0m pipelines: whether the driver's own cache has the shaders of our blobs \x1b[3mcold\x1b[0m\x1b[2m=\x1b[0m{v} \x1b[3mmedian_driver_ms\x1b[0m\x1b[2m=\x1b[0m912.4 \x1b[3mmode\x1b[0m\x1b[2m=\x1b[0mSay");
        assert_eq!((passo_shaders(&frio("true")), passo_shaders(&frio("false"))), (Some(PassoShaders::CacheFrio), None));
        // patch 379 da V124l, com o formato copiado byte a byte de um log do larp
        let real = "\x1b[2m2026-12-11T15:58:19.926083Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mlarp_gpu::pipeline::make\x1b[0m\x1b[2m:\x1b[0m pipelines: being made \x1b[3mmade\x1b[0m\x1b[2m=\x1b[0m41755 \x1b[3mof\x1b[0m\x1b[2m=\x1b[0m83509";
        // linhas do log da V124l no PC1: a contagem começa antes de a lista estar toda lida
        let l = |made: u64, of: u64| format!("\x1b[2m2026-12-12T05:45:58.309470Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mlarp_gpu::pipeline::make\x1b[0m\x1b[2m:\x1b[0m pipelines: being made \x1b[3mmade\x1b[0m\x1b[2m=\x1b[0m{made} \x1b[3mof\x1b[0m\x1b[2m=\x1b[0m{of}");
        for (made, of) in [(6, 6), (11929, 73461), (12004, 83712)] {
            assert_eq!(passo_shaders(&l(made, of)), Some(PassoShaders::Montando { feito: made, total: of, pct: None, resta: None }));
        }
        assert_eq!(passo_shaders("INFO larp_gpu::pipeline::make: pipelines: graphics pipeline residency keep_graphics_pipelines=false"), None);
        assert_eq!(passo_shaders(real), Some(PassoShaders::Montando { feito: 41755, total: 83509, pct: None, resta: None }));
        assert_eq!(passo_shaders("INFO x: pipelines: every queued one is made, the title gets its input made=83664"), Some(PassoShaders::Montados));
        assert_eq!(passo_shaders("INFO x: pipelines: preload done, leaving made=1"), Some(PassoShaders::Gravados));
        assert_eq!(passo_shaders("INFO x: pipelines: graphics pipeline residency keep=false"), None);

        // arquivo crescendo, com uma linha cortada ao meio entre duas leituras
        let f = std::env::temp_dir().join(format!("vbl-log-{}.log", std::process::id()));
        std::fs::write(&f, "ruido\nx pipelines: being made made=1 of=4\nx pipelines: being ma").unwrap();
        let mut l = LeitorLog::novo(f.clone());
        assert_eq!(l.ler(), vec![PassoShaders::Montando { feito: 1, total: 4, pct: None, resta: None }]);
        assert!(l.ler().is_empty());
        let mut a = std::fs::OpenOptions::new().append(true).open(&f).unwrap();
        std::io::Write::write_all(&mut a, b"de made=3 of=4\n").unwrap();
        assert_eq!(l.ler(), vec![PassoShaders::Montando { feito: 3, total: 4, pct: None, resta: None }]);
        std::fs::remove_file(&f).unwrap();
    }

    #[test]
    fn le_a_placa_em_que_o_jogo_abriu() {
        let f = std::env::temp_dir().join(format!("vbl-placa-{}.log", std::process::id()));
        let diz = |t: &str| { std::fs::write(&f, t).unwrap(); placa_do_log(&f) };
        let linha = "\x1b[2m2026-12-12T12:00:00Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mlarp_gpu::host\x1b[0m\x1b[2m:\x1b[0m host device: selected high-performance adapter \x1b[3madapter\x1b[0m\x1b[2m=\x1b[0mNVIDIA GeForce RTX 3060 \x1b[3mvendor\x1b[0m\x1b[2m=\x1b[0m0x10de \x1b[3mvram_mb\x1b[0m\x1b[2m=\x1b[0m12115";
        assert_eq!(diz(&format!("ruido\n{linha}\nresto")), Some("NVIDIA GeForce RTX 3060".into()));
        assert_eq!(diz(linha), None, "linha pela metade");
        assert_eq!(diz("INFO host device: skipping adapter without enhanced barriers adapter=GTX 1060 vendor=0x10de vram_mb=6144\nINFO host device: selected high-performance adapter adapter=AMD Radeon(TM) 780M vendor=0x1002 vram_mb=512\n"), Some("AMD Radeon(TM) 780M".into()));
        assert_eq!((diz("INFO host device: D3D12 device made\n"), placa_do_log(Path::new("nao-existe"))), (None, None));
        std::fs::remove_file(&f).unwrap();
    }

    /// a placa e o driver dos testes
    const A: &str = "1002:73FF 32.0.21030.2001";

    #[test]
    fn driver_ou_placa_novos_preparam_de_novo() {
        let t = std::env::temp_dir().join(format!("vblank-driver-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(t.join("cache")).unwrap();
        let (novo, outra) = ("1002:73FF 32.0.21040.1000", "10DE:2684 32.0.15.9000");
        let diz = |v: &str, p: &str, placa: &str| (aquecimento(&t, v, p, placa), motivo(&t, v, p, placa));
        use {Aquecimento::*, Motivo::*};
        assert_eq!(diz("1", "leve", A), (PrimeiraVez, Primeira));
        std::fs::write(t.join("cache/created-pipelines.bin"), b"VICPSOS1").unwrap();
        marcar_aquecido(&t, "1", "leve", A).unwrap();
        assert_eq!(diz("1", "leve", A), (Pronto, Nenhum));
        assert_eq!(diz("1", "leve", novo), (Aquecer, Driver));
        assert_eq!(diz("1", "leve", outra), (Aquecer, Placa));
        // não deu para ler a placa agora: não inventa uma troca
        assert_eq!((diz("1", "leve", ""), diz("1", "leve", "1002:73FF")), ((Pronto, Nenhum), (Pronto, Nenhum)));
        // outra build ou perfil, nunca preparados: vale o último preparo concluído
        assert_eq!((diz("2", "leve", A), diz("2", "leve", novo), diz("1", "media", outra)), ((Aquecer, Nenhum), (Aquecer, Driver), (Aquecer, Placa)));
        // o preparo com o driver novo parou no meio: agora continua; com um terceiro driver, não
        marcar_comeco(&t, "1", "leve", novo).unwrap();
        assert_eq!((diz("1", "leve", novo), diz("1", "leve", outra)), ((Aquecer, Continua), (Aquecer, Placa)));
        // voltou para o driver antigo sem terminar: o que ele tinha continua no disco
        assert_eq!(diz("1", "leve", A), (Pronto, Nenhum));
        // terminou: fica pronto com o novo, e nada resta para continuar
        marcar_aquecido(&t, "1", "leve", novo).unwrap();
        assert_eq!((diz("1", "leve", novo), diz("1", "leve", outra), diz("2", "leve", novo)), ((Pronto, Nenhum), (Aquecer, Placa), (Aquecer, Nenhum)));
        // marca de um launcher antigo, só com "ok": continua valendo até a próxima partida completa
        std::fs::write(marca(&t, "3", "leve"), "ok").unwrap();
        assert_eq!(diz("3", "leve", outra), (Pronto, Nenhum));
        // conta/permissão: o preparo feito como administrador não vale para o usuário comum (e vice-versa)
        let (adm, comum) = (com_contexto(A, "u1e1"), com_contexto(A, "u1e0"));
        marcar_aquecido(&t, "4", "leve", &adm).unwrap();
        assert_eq!(diz("4", "leve", &adm), (Pronto, Nenhum));
        assert_eq!(diz("4", "leve", &comum), (Aquecer, Conta));
        assert_eq!(diz("4", "leve", &com_contexto(A, "u2e1")), (Aquecer, Conta));
        // marca antiga (sem conta) ou leitura sem conta: não inventa troca
        marcar_aquecido(&t, "5", "leve", A).unwrap();
        assert_eq!((diz("5", "leve", &adm), diz("4", "leve", A)), ((Pronto, Nenhum), (Pronto, Nenhum)));
        // sem placa lida não há marca nem conta
        assert_eq!(com_contexto("", "u1e1"), "");
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn decide_o_aquecimento() {
        let t = std::env::temp_dir().join(format!("vbl-aq-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(t.join("cache")).unwrap();
        assert_eq!(aquecimento(&t, "0.1.0", "leve", A), Aquecimento::PrimeiraVez);
        // lista vazia não conta
        std::fs::create_dir_all(t.join("cache/pipelines")).unwrap();
        std::fs::write(t.join("cache/pipelines/created-pipelines.bin"), b"").unwrap();
        assert_eq!(aquecimento(&t, "0.1.0", "leve", A), Aquecimento::PrimeiraVez);
        std::fs::write(t.join("cache/pipelines/created-pipelines.bin"), b"VICPSOS1").unwrap();
        assert_eq!(aquecimento(&t, "0.1.0", "leve", A), Aquecimento::Aquecer);
        marcar_aquecido(&t, "0.1.0", "leve", A).unwrap();
        assert_eq!(aquecimento(&t, "0.1.0", "leve", A), Aquecimento::Pronto);
        // outro perfil ou outra build: aquece de novo
        assert_eq!(aquecimento(&t, "0.1.0", "maxima", A), Aquecimento::Aquecer);
        assert_eq!(aquecimento(&t, "0.1.1", "leve", A), Aquecimento::Aquecer);
        // nome estranho não escapa da pasta de marcas
        marcar_aquecido(&t, "../../x", "a/b", A).unwrap();
        assert!(t.join("cache").join(MARCAS).join(".._.._x__a_b").is_file());
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn threads_respeitam_ram_e_placa() {
        use crate::sistema::{AMD, INTEL, NVIDIA};
        let v = Path::new("");
        let n = |threads, ram_mb, fabricante| {
            let p = |aquecer| Pedido { build: v, jogo_exe: v, raiz: v, perfil: "leve", fsr4: false, hw: None, mod_menu: false, dred: false, vram_mb: 8192, threads, ram_mb, fabricante, aquecer };
            assert_eq!(threads_de(&p(true)), threads_de(&p(false)), "hoje os dois limites são iguais");
            threads_de(&p(true))
        };
        let gb = |g: u64| Some(g * 1024);
        // bordas da RAM (o Windows informa um pouco menos que o vendido: 16 GB aparecem como 15,x)
        for (ram, quer) in [(gb(4), 4), (gb(8), 4), (gb(10), 4), (Some(10 * 1024 + 1), 8), (gb(14), 8), (Some(14 * 1024 + 1), 12), (Some(16_290), 12), (gb(64), 12), (None, 4)] {
            assert_eq!(n(28, ram, NVIDIA), quer, "{ram:?}");
        }
        assert_eq!((n(28, gb(16), INTEL), n(28, gb(16), AMD), n(28, gb(64), AMD)), (12, 8, 8));
        assert_eq!((n(28, gb(64), 0), n(28, gb(64), 0x1234), n(28, None, 0)), (8, 8, 4), "placa desconhecida");
        assert_eq!(n(28, gb(8), AMD), 4, "vale o menor teto");
        // poucos núcleos mandam mais que os tetos, e nunca menos de 2
        assert_eq!((n(6, gb(64), NVIDIA), n(6, gb(64), AMD), n(1, gb(64), NVIDIA), n(1, None, 0)), (6, 6, 2, 2));
    }

    #[test]
    fn menu_de_mods_so_vai_no_ambiente_quando_a_build_traz_e_a_pessoa_nao_desligou() {
        let perfis = Perfis::de_texto(include_str!("../../dados/perfis.json")).unwrap();
        let b = Path::new("C:\\build\\bin\\..");
        let com = |mod_menu| {
            let jogo = Path::new("C:\\dump\\jogo.exe");
            let p = Pedido { build: b, jogo_exe: jogo, raiz: Path::new("C:\\raiz"), perfil: "leve", fsr4: true, hw: None, mod_menu, dred: false, vram_mb: 8192, threads: 8, ram_mb: Some(16_000), fabricante: 0, aquecer: false };
            planejar_com(&p, &perfis, "t", None).unwrap().env
        };
        assert_eq!(com(true).get("LARP_MOD_MENU").map(String::as_str), Some("1"));
        assert!(!com(false).contains_key("LARP_MOD_MENU"));
    }

    #[test]
    fn dred_so_depois_de_fechamento_com_erro() {
        let perfis = Perfis::de_texto(include_str!("../../dados/perfis.json")).unwrap();
        let env = |dred| {
            let jogo = Path::new("C:\\dump\\jogo.exe");
            let p = Pedido { build: Path::new("C:\\build\\bin\\.."), jogo_exe: jogo, raiz: Path::new("C:\\raiz"), perfil: "leve", fsr4: true, hw: None, mod_menu: false, dred, vram_mb: 8192, threads: 8, ram_mb: Some(16_000), fabricante: 0, aquecer: false };
            planejar_com(&p, &perfis, "t", None).unwrap().env
        };
        // abertura normal: nada de DRED (padrão do larp)
        assert!(!env(false).contains_key("LARP_D3D12_DRED"));
        // depois de um fechamento com erro: liga; depois de uma sessão que terminou bem: desliga
        assert!(dred_depois(-1) && dred_depois(3) && !dred_depois(0));
        assert_eq!(env(dred_depois(1)).get("LARP_D3D12_DRED").map(String::as_str), Some("1"));
        assert!(!env(dred_depois(0)).contains_key("LARP_D3D12_DRED"));
    }

    #[test]
    fn preparo_interrompido_continua() {
        let t = std::env::temp_dir().join(format!("vblank-parcial-{}-{}", std::process::id(), line!()));
        std::fs::create_dir_all(t.join("cache/pipelines")).unwrap();
        assert!(!(motivo(&t, "1", "leve", A) == Motivo::Continua));
        marcar_comeco(&t, "1", "leve", A).unwrap();
        assert!(!(motivo(&t, "1", "leve", A) == Motivo::Continua), "fechou antes de gravar qualquer coisa: é a primeira vez de novo");
        std::fs::write(t.join("cache/pipelines/created-pipelines.bin"), b"VICPSOS1").unwrap();
        assert!((motivo(&t, "1", "leve", A) == Motivo::Continua) && !(motivo(&t, "2", "leve", A) == Motivo::Continua));
        marcar_aquecido(&t, "1", "leve", A).unwrap();
        assert!(!(motivo(&t, "1", "leve", A) == Motivo::Continua));

        let log = t.join("x.log");
        let diz = |s: &str| std::fs::write(&log, s).unwrap();
        diz("pipelines: whether the driver's own cache has the shaders of our blobs cold=true\n");
        assert!(preparo_completo(&log, true), "a linha do 405 não é contagem");
        diz("pipelines: being made made=10 of=90\n");
        assert!(!preparo_completo(&log, true) && !preparo_completo(&log, false));
        diz("pipelines: being made made=90 of=90\npipelines: every queued one is made, the title gets its input made=90\n");
        assert!(!preparo_completo(&log, true) && preparo_completo(&log, false));
        diz("pipelines: being made made=90 of=90\npipelines: preload done, leaving made=90\n");
        assert!(preparo_completo(&log, true));
        diz("nada sobre shaders\n");
        assert!(preparo_completo(&log, true) && preparo_completo(&log, false));
    }
}

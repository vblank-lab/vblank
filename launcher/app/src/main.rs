// Sem console no Windows (é um app de janela).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Janela do launcher vblank.lab. Toda a lógica está no crate `vblank-core`;
//! aqui ficam só os comandos que a interface chama e os eventos de progresso.

mod sono;

use serde::Serialize;
use sono::avisar;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager, State};
use vblank_core::assinatura::Chaves;
use vblank_core::checklist::{self, EstadoBuild, Fatos};
use vblank_core::dump::{self, RelatorioDump, Requisitos};
use vblank_core::estado::Estado;
use vblank_core::rede::Politica;
use vblank_core::{atualizar, espaco, idioma, instalacao, jogar, manifesto, pastas, perfis, sistema, Erro};

// ---------------------------------------------------------------- estado da sessão

#[derive(Default)]
struct App {
    estado: Mutex<Estado>,
    baixando: Mutex<Option<u8>>,
    erro_build: Mutex<Option<String>>,
    build_ok: Mutex<Option<(PathBuf, String)>>,
    exe_conhecido: Mutex<Option<(PathBuf, u64, Option<bool>)>>,
    /// launcher novo achado com o launcher já aberto (aviso "reiniciar agora")
    atualizacao: Mutex<Option<String>>,
    /// build nova sendo baixada ou recém-instalada: versão e "o que mudou"
    build_nova: Mutex<Option<Novidade>>,
    jogo_aberto: AtomicBool,
    aquecendo: AtomicBool,
    atualizando: AtomicBool,
    log: Mutex<Vec<String>>,
    /// a pasta existe, mas não dá para gravar nela (conferido ao abrir e ao trocar de pasta)
    sem_permissao: AtomicBool,
    /// trava de "um launcher por vez"; solta logo antes de reabrir já atualizado
    unica: Mutex<Option<sistema::Unica>>,
    /// a última partida abriu numa placa que não é a que a tela mostrou: o nome dela
    outra_placa: Mutex<Option<String>>,
    /// launcher suspenso enquanto o jogo está na tela
    sono: sono::Sono,
}

static GPU: OnceLock<Option<sistema::Gpu>> = OnceLock::new();

fn gpu() -> Option<sistema::Gpu> {
    GPU.get_or_init(sistema::gpu).clone()
}

#[derive(Serialize)]
struct ErroUi {
    codigo: String,
    detalhe: String,
}

impl From<Erro> for ErroUi {
    fn from(e: Erro) -> Self {
        ErroUi { codigo: e.codigo.to_string(), detalhe: e.detalhe }
    }
}

type R<T> = Result<T, ErroUi>;

/// `vblank.lab.fonte.txt` ao lado do exe (servidor de teste na rede local), lido uma vez.
fn fonte_lan() -> Option<&'static manifesto::Fonte> {
    static F: OnceLock<Option<manifesto::Fonte>> = OnceLock::new();
    F.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        manifesto::fonte_ao_lado(exe.parent()?)
    })
    .as_ref()
}

/// Versão deste launcher. Só na compilação de teste dá para fingir uma mais velha
/// (o teste ponta a ponta simula "existe launcher novo").
fn versao_atual() -> String {
    #[cfg(feature = "dev")]
    if let Ok(v) = std::env::var("VBLANK_DEV_VERSAO") {
        return v;
    }
    vblank_core::VERSAO.to_string()
}

#[derive(Clone, Serialize)]
struct Novidade {
    versao: String,
    notas: Option<String>,
}

fn notas_de(m: &manifesto::Manifesto, e: &Estado) -> Option<String> {
    let id = e.idioma.clone().unwrap_or_else(|| idioma::do_windows().to_string());
    m.notas_em(&id).map(str::to_string)
}

fn politica() -> Politica {
    // HTTP na LAN só quando o arquivo de fonte existe; a assinatura é conferida do mesmo jeito.
    Politica { permitir_local: cfg!(feature = "dev"), permitir_lan: fonte_lan().is_some() }
}

fn chaves() -> Chaves {
    #[cfg(feature = "dev")]
    if let Ok(extra) = std::env::var("VBLANK_DEV_PUBKEY") {
        return Chaves::de_base64(&[vblank_core::assinatura::CHAVE_OFICIAL.trim(), extra.trim()]).expect("VBLANK_DEV_PUBKEY");
    }
    Chaves::oficial()
}

/// Variável que muda a fonte das atualizações: só existe na compilação de teste.
fn var_dev(_nome: &str) -> Option<String> {
    #[cfg(feature = "dev")]
    return std::env::var(_nome).ok();
    #[cfg(not(feature = "dev"))]
    None
}

fn url_manifesto(e: &Estado) -> String {
    var_dev("VBLANK_MANIFEST_URL")
        .or_else(|| fonte_lan().and_then(|f| f.build.clone()))
        .or_else(|| e.manifesto_url.clone())
        .unwrap_or_else(|| manifesto::URL_PADRAO.to_string())
}

fn url_launcher() -> String {
    var_dev("VBLANK_LAUNCHER_URL")
        .or_else(|| fonte_lan().and_then(|f| f.launcher.clone()))
        .unwrap_or_else(|| manifesto::URL_LAUNCHER.to_string())
}

/// Procura launcher novo no canal do launcher. `None` = está em dia.
fn launcher_novo(st: &App) -> Result<Option<(manifesto::Manifesto, String)>, Erro> {
    let e = st.estado.lock().unwrap().clone();
    let url = url_launcher();
    let m = manifesto::buscar(&url, &chaves(), politica(), e.serial_launcher)?;
    // só o manifesto do próprio canal mexe no número: o da build, servido aqui por engano, não conta
    if m.launcher.is_some() {
        let mut est = st.estado.lock().unwrap();
        est.serial_launcher = est.serial_launcher.max(m.serial);
    }
    st.salvar();
    let nova = atualizar::disponivel(&m, &versao_atual()).is_some()
        && !std::env::current_exe().is_ok_and(|exe| atualizar::ja_instalado(&m, &exe));
    Ok(nova.then_some((m, url)))
}

fn raiz_de(e: &Estado) -> PathBuf {
    e.raiz.clone().unwrap_or_else(pastas::raiz_padrao)
}

fn dump_de(e: &Estado) -> PathBuf {
    e.dump_externo.clone().unwrap_or_else(|| raiz_de(e).join("dump"))
}

impl App {
    fn registrar(&self, msg: impl AsRef<str>) {
        let linha = format!("{} {}", agora(), msg.as_ref());
        let raiz = raiz_de(&self.estado.lock().unwrap());
        if pastas::criada(&raiz) {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(raiz.join("logs").join("launcher.log")) {
                let _ = writeln!(f, "{linha}");
            }
        }
        let mut l = self.log.lock().unwrap();
        l.push(linha);
        if l.len() > 300 {
            l.drain(..100);
        }
    }

    fn salvar(&self) {
        let _ = self.estado.lock().unwrap().salvar();
    }
}

fn agora() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (dias, h, m, ss) = ((s / 86400) as i64, (s / 3600) % 24, (s / 60) % 60, s % 60);
    // dias desde 1970 → data civil (algoritmo de Howard Hinnant)
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = yoe + era * 400 + if mes <= 2 { 1 } else { 0 };
    format!("[{ano}-{mes:02}-{dia:02} {h:02}:{m:02}:{ss:02} UTC]")
}

fn carimbo() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("{s}")
}

/// Requisitos do dump: os da build (assinada) se houver, senão os embutidos.
fn requisitos(build: Option<&Path>) -> Requisitos {
    build
        .and_then(|b| std::fs::read_to_string(b.join("dump-requisitos.json")).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(Requisitos::padrao)
}

// ---------------------------------------------------------------- comandos

#[derive(Serialize)]
struct Inicial {
    versao: String,
    idioma: String,
    idiomas: Vec<&'static str>,
    perfil: Option<String>,
    raiz: String,
    autojogar: bool,
    /// na compilação de teste, encurta o intervalo entre procuras (padrão 30 min)
    intervalo_s: u64,
    /// como o jogo fechou, se a página caiu enquanto ele estava aberto
    fim: Option<i32>,
}

#[tauri::command]
fn inicial(app: State<App>) -> Inicial {
    let mut e = app.estado.lock().unwrap().clone();
    // 1ª execução (ou pasta apagada): cria a pasta sozinha
    if e.raiz.is_none() || !pastas::criada(&raiz_de(&e)) {
        let p = raiz_de(&e);
        if pastas::criar(&p).is_ok() {
            e.raiz = Some(p);
            *app.estado.lock().unwrap() = e.clone();
            app.salvar();
        }
    }
    app.sem_permissao.store(pastas::criada(&raiz_de(&e)) && !pastas::gravavel(&raiz_de(&e)), Ordering::SeqCst);
    app.registrar(format!("vblank.lab {} aberto", versao_atual()));
    // uma vez só: a página recarregada depois de uma queda do WebView2 não joga de novo
    static AUTOJOGOU: AtomicBool = AtomicBool::new(false);
    Inicial {
        versao: versao_atual(),
        idioma: e.idioma.clone().unwrap_or_else(|| idioma::do_windows().to_string()),
        idiomas: idioma::suportados(),
        // escolha antiga de Média ou Máxima (escondidas por ora): vira Leve
        perfil: e.perfil.as_deref().and_then(perfis::migrar).map(str::to_string),
        raiz: raiz_de(&e).display().to_string(),
        autojogar: cfg!(feature = "dev") && std::env::var_os("VBLANK_AUTOJOGAR").is_some() && !sono::reaberto() && !AUTOJOGOU.swap(true, Ordering::SeqCst),
        intervalo_s: intervalo_s(),
        fim: app.sono.fim_ao_abrir(),
    }
}

#[derive(Serialize)]
struct Conferencia {
    checklist: checklist::Checklist,
    recomendado: &'static str,
    gpu: Option<sistema::Gpu>,
    outra_placa: Option<String>,
    raiz: String,
    dump: String,
    dump_externo: bool,
    livre_gb: Option<u64>,
    jogo_aberto: bool,
    aquecendo: bool,
    atualizacao: Option<String>,
    build_nova: Option<Novidade>,
    build_ausente: bool,
    /// por perfil: "primeira", "continua" (o preparo parou no meio) ou "" (nada a avisar)
    preparo: std::collections::BTreeMap<&'static str, jogar::Motivo>,
    /// a build instalada tem o menu de mods: só então a apresentação aparece
    menu_mods: bool,
    menu_visto: bool,
}

#[tauri::command]
async fn conferir(app: AppHandle) -> R<Conferencia> {
    tauri::async_runtime::spawn_blocking(move || conferir_agora(&app.state::<App>()))
        .await
        .map_err(|e| ErroUi { codigo: "interno".into(), detalhe: e.to_string() })
}

fn estado_build(app: &App, builds: &Path) -> (EstadoBuild, Option<PathBuf>) {
    if let Some(p) = *app.baixando.lock().unwrap() {
        return (EstadoBuild::Baixando { pct: p }, None);
    }
    if let Some(pasta) = instalacao::pasta_atual(builds) {
        let cache = app.build_ok.lock().unwrap().clone();
        if let Some((p, v)) = cache.filter(|(p, _)| *p == pasta) {
            return (EstadoBuild::Pronta { versao: v }, Some(p));
        }
        match instalacao::conferir_build(&pasta, &chaves()) {
            Ok(info) => {
                *app.build_ok.lock().unwrap() = Some((pasta.clone(), info.versao.clone()));
                return (EstadoBuild::Pronta { versao: info.versao }, Some(pasta));
            }
            Err(e) => {
                app.registrar(format!("build instalada não confere: {e}"));
                return (EstadoBuild::Erro { codigo: e.codigo.into() }, None);
            }
        }
    }
    match app.erro_build.lock().unwrap().clone() {
        Some(c) if c == "rede" => (EstadoBuild::SemConexao, None),
        Some(c) => (EstadoBuild::Erro { codigo: c }, None),
        None => (EstadoBuild::Ausente, None),
    }
}

fn avaliar_dump(app: &App, pasta: &Path, req: &Requisitos) -> RelatorioDump {
    let mut r = dump::avaliar(Some(pasta), req, false).unwrap_or_default();
    // o BLAKE3 do exe (~0,2 s) só é refeito se o exe mudar
    if let Some(d) = &r.pasta {
        let exe = d.join(&req.exe);
        if let Ok(m) = std::fs::metadata(&exe) {
            let cache = app.exe_conhecido.lock().unwrap().clone();
            r.exe_conhecido = match cache {
                Some((p, t, v)) if p == exe && t == m.len() => v,
                _ => {
                    let v = dump::avaliar(Some(pasta), req, true).ok().and_then(|x| x.exe_conhecido);
                    *app.exe_conhecido.lock().unwrap() = Some((exe, m.len(), v));
                    v
                }
            };
        }
    }
    r
}

fn conferir_agora(app: &App) -> Conferencia {
    let e = app.estado.lock().unwrap().clone();
    let raiz = raiz_de(&e);
    let builds = raiz.join("builds");
    let (build, pasta_build) = estado_build(app, &builds);
    let req = requisitos(pasta_build.as_deref());
    let rel = avaliar_dump(app, &dump_de(&e), &req);
    let g = gpu();
    let versao = instalacao::pasta_atual(&raiz.join("builds")).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default();
    let placa = jogar::com_contexto(&g.as_ref().map(sistema::Gpu::marca).unwrap_or_default(), &sistema::contexto());
    let liberados = || perfis::IDS.into_iter().filter(|p| perfis::disponivel(p));
    let preparado = liberados().any(|p| jogar::aquecimento(&raiz, &versao, p, &placa) == jogar::Aquecimento::Pronto);
    let discos = espaco::discos(&raiz, preparado);
    let livre = discos.iter().find(|d| !d.so_driver).map(|d| d.livre);
    let fatos = Fatos { pasta_criada: pastas::criada(&raiz), pasta_sem_permissao: app.sem_permissao.load(Ordering::SeqCst), dump: rel.clone(), build: build.clone(), gpu: g.clone(), discos, controle: sistema::controle(), espelhos: sistema::espelhos(), memoria: vblank_core::memoria::ler(), preparo_pendente: !preparado };
    let recomendado = g.as_ref().map(|g| perfis::recomendar(g.vram_mb, g.integrada, sistema::nucleos())).unwrap_or("leve");
    let preparo = liberados().map(|p| (p, jogar::motivo(&raiz, &versao, p, &placa)));
    Conferencia {
        preparo: preparo.collect(),
        checklist: checklist::montar(&fatos),
        recomendado,
        gpu: g,
        outra_placa: app.outra_placa.lock().unwrap().clone(),
        raiz: raiz.display().to_string(),
        dump: rel.pasta.unwrap_or_else(|| dump_de(&e)).display().to_string(),
        dump_externo: e.dump_externo.is_some(),
        livre_gb: livre.map(|l| l / (1024 * 1024 * 1024)),
        jogo_aberto: app.jogo_aberto.load(Ordering::SeqCst),
        aquecendo: app.aquecendo.load(Ordering::SeqCst),
        atualizacao: app.atualizacao.lock().unwrap().clone(),
        build_nova: app.build_nova.lock().unwrap().clone(),
        build_ausente: matches!(build, EstadoBuild::Ausente | EstadoBuild::SemConexao | EstadoBuild::Erro { .. }),
        menu_mods: pasta_build.as_deref().is_some_and(perfis::menu_na_build),
        menu_visto: e.menu_visto,
    }
}

#[tauri::command]
async fn mudar_raiz(app: AppHandle) -> R<Option<String>> {
    let Some(p) = tauri::async_runtime::spawn_blocking(|| rfd::FileDialog::new().pick_folder()).await.ok().flatten() else {
        return Ok(None);
    };
    let alvo = if p.file_name().map(|n| n.eq_ignore_ascii_case("vblank.lab")).unwrap_or(false) { p } else { p.join("vblank.lab") };
    pastas::criar(&alvo)?;
    let st = app.state::<App>();
    st.estado.lock().unwrap().raiz = Some(alvo.clone());
    *st.build_ok.lock().unwrap() = None;
    *st.erro_build.lock().unwrap() = None;
    st.sem_permissao.store(false, Ordering::SeqCst); // `criar` acabou de provar que grava
    st.salvar();
    st.registrar(format!("pasta do vblank.lab: {}", alvo.display()));
    Ok(Some(alvo.display().to_string()))
}

#[tauri::command]
async fn escolher_dump(app: AppHandle) -> R<Option<String>> {
    let Some(p) = tauri::async_runtime::spawn_blocking(|| rfd::FileDialog::new().pick_folder()).await.ok().flatten() else {
        return Ok(None);
    };
    let st = app.state::<App>();
    let req = Requisitos::padrao();
    match dump::localizar(&p, &req) {
        Some(d) => {
            st.estado.lock().unwrap().dump_externo = Some(d.clone());
            st.salvar();
            st.registrar(format!("dump em outra pasta: {}", d.display()));
            Ok(Some(d.display().to_string()))
        }
        None => Err(ErroUi { codigo: "dump_nao_achado".into(), detalhe: p.display().to_string() }),
    }
}

#[tauri::command]
fn usar_dump_padrao(app: State<App>) {
    app.estado.lock().unwrap().dump_externo = None;
    app.salvar();
}

#[tauri::command]
fn criar_pasta(app: State<App>) -> R<()> {
    let raiz = raiz_de(&app.estado.lock().unwrap());
    pastas::criar(&raiz)?;
    app.estado.lock().unwrap().raiz = Some(raiz);
    app.sem_permissao.store(false, Ordering::SeqCst);
    app.salvar();
    Ok(())
}

#[tauri::command]
fn abrir(app: State<App>, qual: String) -> R<()> {
    let e = app.estado.lock().unwrap().clone();
    let raiz = raiz_de(&e);
    let alvo = match qual.as_str() {
        "raiz" => raiz,
        "dump" => dump_de(&e),
        "logs" => raiz.join("logs"),
        _ => return Err(ErroUi { codigo: "interno".into(), detalhe: "pasta desconhecida".into() }),
    };
    std::fs::create_dir_all(&alvo).ok();
    std::process::Command::new("explorer.exe").arg(&alvo).spawn().map_err(|e| ErroUi { codigo: "interno".into(), detalhe: e.to_string() })?;
    Ok(())
}

#[derive(Clone, Serialize)]
struct Progresso {
    fase: instalacao::Fase,
    pct: u8,
    baixado: u64,
    total: u64,
}

#[tauri::command]
fn baixar_build(app: AppHandle) {
    let st = app.state::<App>();
    // nunca troca a build com o jogo aberto: a interface tenta de novo quando ele fechar
    if st.jogo_aberto.load(Ordering::SeqCst) {
        return;
    }
    {
        let mut b = st.baixando.lock().unwrap();
        if b.is_some() {
            return;
        }
        *b = Some(0);
    }
    *st.erro_build.lock().unwrap() = None;
    let app2 = app.clone();
    std::thread::spawn(move || {
        let st = app2.state::<App>();
        let e = st.estado.lock().unwrap().clone();
        let url = url_manifesto(&e);
        st.registrar(format!("procurando build em {url}"));
        let r = manifesto::buscar(&url, &chaves(), politica(), e.serial_visto).and_then(|m| {
            m.build_arq()?; // manifesto de outro canal não mexe no número
            {
                let mut est = st.estado.lock().unwrap();
                est.serial_visto = est.serial_visto.max(m.serial);
            }
            st.salvar();
            let atual = instalacao::pasta_atual(&raiz_de(&e).join("builds")).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()));
            let nova = m.build_arq()?.versao.clone();
            if atual.as_deref() != Some(nova.as_str()) {
                *st.build_nova.lock().unwrap() = Some(Novidade { versao: nova, notas: notas_de(&m, &e) });
            }
            let mut ultimo = 255u8;
            let mut t_ult = std::time::Instant::now();
            instalacao::instalar(&m, &url, &raiz_de(&e).join("builds"), &chaves(), politica(), |fase, a, t| {
                let pct = if t == 0 { 0 } else { ((a * 100) / t).min(100) as u8 };
                // no máximo ~10 eventos por segundo: a interface calcula velocidade e tempo restante
                let agora_ms = std::time::Instant::now();
                if pct != ultimo || fase != instalacao::Fase::Baixando || agora_ms.duration_since(t_ult).as_millis() >= 100 {
                    t_ult = agora_ms;
                    ultimo = pct;
                    *st.baixando.lock().unwrap() = Some(pct);
                    avisar(&app2, "progresso", Progresso { fase, pct, baixado: a, total: t });
                }
                true
            })
        });
        *st.baixando.lock().unwrap() = None;
        *st.build_ok.lock().unwrap() = None;
        match &r {
            Ok(i) => st.registrar(format!("build {} instalada e conferida", i.versao)),
            Err(e) => {
                st.registrar(format!("build: {e}"));
                *st.erro_build.lock().unwrap() = Some(e.codigo.to_string());
            }
        }
        avisar(&app2, "build_fim", r.is_ok());
    });
}

#[derive(Serialize)]
struct Jogada {
    /// o que acontece com os shaders antes da partida
    aquecimento: jogar::Aquecimento,
    motivo: jogar::Motivo,
}

/// Fora da thread da janela: conferir o SHA-256 da build inteira leva alguns segundos e congelaria a tela.
#[tauri::command]
async fn jogar_agora(app: AppHandle, perfil: String) -> R<Jogada> {
    tauri::async_runtime::spawn_blocking(move || jogar_ja(app, perfil))
        .await
        .map_err(|e| ErroUi { codigo: "interno".into(), detalhe: e.to_string() })?
}

fn jogar_ja(app: AppHandle, perfil: String) -> R<Jogada> {
    let st = app.state::<App>();
    if !perfis::IDS.contains(&perfil.as_str()) {
        return Err(ErroUi { codigo: "perfis".into(), detalhe: perfil });
    }
    if !perfis::disponivel(&perfil) {
        return Err(ErroUi { codigo: "perfil_em_breve".into(), detalhe: perfil });
    }
    if st.baixando.lock().unwrap().is_some() {
        return Err(ErroUi { codigo: "build_ausente".into(), detalhe: "build sendo trocada".into() });
    }
    if st.jogo_aberto.swap(true, Ordering::SeqCst) {
        return Err(ErroUi { codigo: "jogo_aberto".into(), detalhe: String::new() });
    }
    let r = preparar_e_jogar(&app, perfil);
    if let Err(e) = &r {
        st.registrar(format!("JOGAR: {} {}", e.codigo, e.detalhe));
        // a build mudou no disco (antivírus, por exemplo): reconfere, e a tela oferece baixar de novo
        *st.build_ok.lock().unwrap() = None;
        st.jogo_aberto.store(false, Ordering::SeqCst);
    }
    r
}

fn preparar_e_jogar(app: &AppHandle, perfil: String) -> R<Jogada> {
    let st = app.state::<App>();
    let e = {
        let mut e = st.estado.lock().unwrap();
        e.perfil = Some(perfil.clone());
        e.clone()
    };
    st.salvar();
    let raiz = raiz_de(&e);
    let build = instalacao::pasta_atual(&raiz.join("builds")).ok_or_else(|| Erro::novo("build_ausente", ""))?;
    let versao_build = build.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let req = requisitos(Some(&build));
    let rel = dump::avaliar(Some(&dump_de(&e)), &req, false)?;
    if !rel.completo() {
        return Err(Erro::novo("dump_incompleto", "").into());
    }
    let jogo = rel.pasta.unwrap().join(&req.exe);
    let g = gpu();
    let fsr4 = g.as_ref().map(|g| g.fsr4).unwrap_or(false);
    let vram_mb = g.as_ref().map(|g| g.vram_mb).unwrap_or(0);
    let fabricante = g.as_ref().map(|g| g.fabricante).unwrap_or(0);
    let placa = jogar::com_contexto(&g.as_ref().map(sistema::Gpu::marca).unwrap_or_default(), &sistema::contexto());
    let aq = jogar::aquecimento(&raiz, &versao_build, &perfil, &placa);
    let motivo = jogar::motivo(&raiz, &versao_build, &perfil, &placa);
    let pedido = |aquecer| jogar::Pedido { build: &build, jogo_exe: &jogo, raiz: &raiz, perfil: &perfil, fsr4, threads: sistema::nucleos(), ram_mb: sistema::ram_mb(), fabricante, vram_mb, aquecer };
    // confere tudo e já cria o processo do aquecimento (ou do jogo) aqui, para o erro voltar à interface
    let selo = carimbo();
    let primeiro = jogar::iniciar(&pedido(aq == jogar::Aquecimento::Aquecer), &chaves(), &selo)?;
    if aq == jogar::Aquecimento::Aquecer {
        st.aquecendo.store(true, Ordering::SeqCst);
    }
    *st.outra_placa.lock().unwrap() = None;
    let nome_placa = g.map(|g| g.nome).unwrap_or_default();
    conferir_placa(app, jogar::arquivo_log(&raiz, aq == jogar::Aquecimento::Aquecer, &selo), nome_placa.clone());
    if aq != jogar::Aquecimento::Pronto {
        let _ = jogar::marcar_comeco(&raiz, &versao_build, &perfil, &placa);
        seguir_shaders(app, jogar::arquivo_log(&raiz, aq == jogar::Aquecimento::Aquecer, &selo));
    }
    st.registrar(format!("JOGAR: perfil {perfil}, build {versao_build}, shaders {aq:?}, motivo {motivo:?}, placa {placa}"));
    let app2 = app.clone();
    let (build, jogo, raiz) = (build.clone(), jogo.clone(), raiz.clone());
    std::thread::spawn(move || {
        let st = app2.state::<App>();
        let mut filho = primeiro;
        let mut log = jogar::arquivo_log(&raiz, aq == jogar::Aquecimento::Aquecer, &selo);
        if aq == jogar::Aquecimento::Aquecer {
            avisar(&app2, "aquecendo", true);
            let ok = filho.wait().map(|s| s.success()).unwrap_or(false) && jogar::preparo_completo(&log, true);
            st.registrar(format!("aquecimento de shaders terminou (ok: {ok})"));
            if ok {
                let _ = jogar::marcar_aquecido(&raiz, &versao_build, &perfil, &placa);
            } else {
                registrar_fim(&st, &log);
            }
            st.aquecendo.store(false, Ordering::SeqCst);
            avisar(&app2, "aquecendo", false);
            let p = jogar::Pedido { build: &build, jogo_exe: &jogo, raiz: &raiz, perfil: &perfil, fsr4, threads: sistema::nucleos(), ram_mb: sistema::ram_mb(), fabricante, vram_mb, aquecer: false };
            let selo = carimbo();
            log = jogar::arquivo_log(&raiz, false, &selo);
            match jogar::iniciar(&p, &chaves(), &selo) {
                Ok(f) => {
                    filho = f;
                    conferir_placa(&app2, log.clone(), nome_placa);
                }
                Err(e) => {
                    st.registrar(format!("jogo não abriu depois do aquecimento: {e}"));
                    *st.build_ok.lock().unwrap() = None;
                    st.jogo_aberto.store(false, Ordering::SeqCst);
                    sono::jogo_fechou(&app2, -1);
                    return;
                }
            }
        }
        st.sono.jogo_abriu(filho.id(), true, aq == jogar::Aquecimento::PrimeiraVez);
        let inicio = std::time::Instant::now();
        let codigo = filho.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
        // partida que terminou bem (e durou o bastante para montar os shaders) conta como aquecida
        if codigo == 0 && inicio.elapsed().as_secs() >= 60 && jogar::preparo_completo(&log, false) {
            let _ = jogar::marcar_aquecido(&raiz, &versao_build, &perfil, &placa);
        }
        st.jogo_aberto.store(false, Ordering::SeqCst);
        st.registrar(format!("jogo fechou (código {codigo})"));
        if codigo != 0 {
            registrar_fim(&st, &log);
        }
        sono::jogo_fechou(&app2, codigo);
    });
    Ok(Jogada { aquecimento: aq, motivo })
}

/// O jogo fechou com erro: as últimas linhas do log dele vão para o registro que a pessoa vê em Detalhes.
fn registrar_fim(st: &App, log: &Path) {
    for l in jogar::fim_do_log(log, 12) {
        st.registrar(format!("  jogo: {l}"));
    }
    st.registrar(format!("log completo: {}", log.display()));
}

/// O jogo escolhe a placa sozinho. Se ele abrir em outra, e não na que a tela mostrou, a pessoa fica sabendo.
fn conferir_placa(app: &AppHandle, log: PathBuf, esperada: String) {
    if esperada.is_empty() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let st = app.state::<App>();
        for _ in 0..240 {
            // lê a situação antes do log: o que foi escrito até o fim ainda conta
            let vivo = st.jogo_aberto.load(Ordering::SeqCst);
            if let Some(usada) = jogar::placa_do_log(&log) {
                if usada != esperada {
                    st.registrar(format!("o jogo abriu em outra placa: {usada} (a tela mostrava {esperada})"));
                    *st.outra_placa.lock().unwrap() = Some(usada);
                    avisar(&app, "outra_placa", ());
                }
                return;
            }
            if !vivo {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

/// Lê o log da rodada e avisa a interface a cada passo real da montagem de shaders.
/// Para sozinho quando tudo foi montado ou quando o jogo fecha.
fn seguir_shaders(app: &AppHandle, log: PathBuf) {
    let app = app.clone();
    std::thread::spawn(move || {
        let st = app.state::<App>();
        let aquecendo = log.file_name().is_some_and(|n| n.to_string_lossy().starts_with("aquecer"));
        let mut leitor = jogar::LeitorLog::novo(log);
        loop {
            // lê a situação antes do log: o que foi escrito até o fim ainda é entregue
            let vivo = if aquecendo { st.aquecendo.load(Ordering::SeqCst) } else { st.jogo_aberto.load(Ordering::SeqCst) };
            for p in leitor.ler() {
                let fim = p == jogar::PassoShaders::Gravados || (!aquecendo && p == jogar::PassoShaders::Montados);
                if !aquecendo {
                    st.sono.preparando(!fim);
                }
                if p == jogar::PassoShaders::CacheFrio {
                    st.registrar("o driver perdeu o cache: os efeitos são compilados de novo");
                }
                avisar(&app, "shaders_passo", p);
                if fim {
                    return;
                }
            }
            if !vivo {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    });
}

#[tauri::command]
fn definir(app: State<App>, idioma: Option<String>, perfil: Option<String>) {
    let mut e = app.estado.lock().unwrap();
    if let Some(i) = idioma.filter(|i| idioma::existe(i)) {
        e.idioma = Some(i);
    }
    if let Some(p) = perfil.as_deref().and_then(perfis::migrar) {
        e.perfil = Some(p.to_string());
    }
    drop(e);
    app.salvar();
}

/// Único link externo do launcher (fixo, não vem da interface).
const FLUXER: &str = "https://fluxer.gg/5QO5Z1Wg";

#[tauri::command]
fn menu_visto(app: State<App>) {
    app.estado.lock().unwrap().menu_visto = true;
    app.salvar();
}

#[tauri::command]
fn abrir_comunidade() {
    let _ = std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", FLUXER]).spawn();
}

#[tauri::command]
fn log_js(app: State<App>, msg: String) {
    let msg: String = msg.chars().filter(|c| !c.is_control()).take(500).collect();
    app.registrar(format!("interface: {msg}"));
}

#[tauri::command]
fn log_texto(app: State<App>) -> String {
    app.log.lock().unwrap().join("\n")
}

fn intervalo_s() -> u64 {
    #[cfg(feature = "dev")]
    if let Some(s) = std::env::var("VBLANK_DEV_INTERVALO_S").ok().and_then(|s| s.parse().ok()) {
        return s;
    }
    30 * 60
}

#[derive(Clone, Serialize)]
struct PassoAtualizacao {
    /// procurando | baixando | atualizando | em_dia | sem_rede | jogo_aberto | falhou
    fase: &'static str,
    versao: Option<String>,
    baixado: u64,
    total: u64,
}

fn passo(app: &AppHandle, fase: &'static str, versao: Option<String>, baixado: u64, total: u64) {
    let _ = app.emit("atualizacao_passo", PassoAtualizacao { fase, versao, baixado, total });
}

/// Baixa, confere, troca o exe e reabre. Devolve só se algo falhou (no sucesso o processo sai).
fn aplicar_launcher(app: &AppHandle, m: &manifesto::Manifesto, url: &str) -> Result<(), Erro> {
    let st = app.state::<App>();
    if st.jogo_aberto.load(Ordering::SeqCst) {
        return Err(Erro::novo("jogo_aberto", "a atualização espera o jogo fechar"));
    }
    if st.atualizando.swap(true, Ordering::SeqCst) {
        return Err(Erro::novo("atualizando", "já está atualizando"));
    }
    let versao = m.launcher.as_ref().map(|l| l.versao.clone());
    let r = (|| {
        let exe = std::env::current_exe()?;
        let mut t_ult = std::time::Instant::now();
        let novo = atualizar::baixar(m, url, &exe, &chaves(), politica(), |a, t| {
            if a == t || t_ult.elapsed().as_millis() >= 100 {
                t_ult = std::time::Instant::now();
                passo(app, "baixando", versao.clone(), a, t);
            }
            true
        })?;
        passo(app, "atualizando", versao.clone(), 1, 1);
        atualizar::trocar(&exe, &novo)?;
        st.registrar(format!("launcher atualizado para {}; reabrindo", versao.clone().unwrap_or_default()));
        let mut c = std::process::Command::new(&exe);
        c.env_remove("VBLANK_DEV_VERSAO");
        // solta a trava antes, senão o launcher novo acharia que já há outro aberto
        drop(st.unica.lock().unwrap().take());
        c.spawn()?;
        Ok(())
    })();
    match r {
        Ok(()) => {
            // dá um instante para a interface mostrar "atualizando" antes de fechar
            std::thread::sleep(std::time::Duration::from_millis(350));
            app.exit(0);
            Ok(())
        }
        Err(e) => {
            st.atualizando.store(false, Ordering::SeqCst);
            st.registrar(format!("atualização do launcher falhou: {e}"));
            Err(e)
        }
    }
}

/// Abertura: antes da tela principal, procura launcher novo. Se houver, baixa, troca e reabre.
/// Sem rede (ou demorando mais que poucos segundos), segue sem travar.
#[tauri::command]
async fn abertura(app: AppHandle) -> String {
    let (tx, rx) = std::sync::mpsc::channel();
    let app2 = app.clone();
    std::thread::spawn(move || {
        let st = app2.state::<App>();
        let r = launcher_novo(&st);
        let _ = tx.send(match r {
            Ok(None) => ("em_dia", None),
            Ok(Some((m, url))) => {
                let v = m.launcher.as_ref().map(|l| l.versao.clone());
                *st.atualizacao.lock().unwrap() = v.clone();
                ("novo", Some((m, url)))
            }
            Err(e) => {
                st.registrar(format!("procura de launcher novo: {e}"));
                ("sem_rede", None)
            }
        });
    });
    let res = tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(std::time::Duration::from_secs(5)))
        .await
        .ok()
        .and_then(|r| r.ok());
    match res {
        None => "sem_rede".into(),
        // jogo aberto por um launcher anterior: atualiza depois (o aviso fica na tela)
        Some(("novo", _)) if app.state::<App>().jogo_aberto.load(Ordering::SeqCst) => "em_dia".into(),
        Some(("novo", Some((m, url)))) => {
            let app3 = app.clone();
            let ok = tauri::async_runtime::spawn_blocking(move || aplicar_launcher(&app3, &m, &url)).await;
            match ok {
                Ok(Ok(())) => "atualizando".into(),
                _ => "falhou".into(),
            }
        }
        Some((f, _)) => f.into(),
    }
}

/// "Reiniciar agora" do aviso de versão nova.
#[tauri::command]
async fn atualizar_launcher(app: AppHandle) -> R<()> {
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> R<()> {
        let st = app2.state::<App>();
        match launcher_novo(&st)? {
            Some((m, url)) => Ok(aplicar_launcher(&app2, &m, &url)?),
            None => Ok(()),
        }
    })
    .await
    .map_err(|e| ErroUi { codigo: "interno".into(), detalhe: e.to_string() })?
}

/// Build nova no canal da build? (comparada com a instalada)
#[tauri::command]
async fn procurar_build(app: AppHandle) -> Option<Novidade> {
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<App>();
        let e = st.estado.lock().unwrap().clone();
        let m = manifesto::buscar(&url_manifesto(&e), &chaves(), politica(), e.serial_visto).ok()?;
        let nova = m.build_arq().ok()?.versao.clone();
        let atual = instalacao::pasta_atual(&raiz_de(&e).join("builds")).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))?;
        (atual != nova).then(|| Novidade { versao: nova, notas: notas_de(&m, &e) })
    })
    .await
    .ok()
    .flatten()
}

/// Com o launcher aberto: a cada 30 min procura launcher novo (só avisa) e build nova
/// (a interface baixa sozinha quando o jogo não está aberto).
fn vigiar_atualizacoes(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(intervalo_s()));
        let st = app.state::<App>();
        if let Ok(Some((m, _))) = launcher_novo(&st) {
            let v = m.launcher.as_ref().map(|l| l.versao.clone());
            *st.atualizacao.lock().unwrap() = v.clone();
            avisar(&app, "atualizacao", v);
        }
        avisar(&app, "procurar_build", ());
    });
}

/// O jogo já estava aberto quando o launcher abriu: trata como nosso até ele fechar.
fn adotar_jogo_aberto(app: &AppHandle) {
    let st = app.state::<App>();
    let builds = raiz_de(&st.estado.lock().unwrap()).join("builds");
    let Some(pid) = sistema::rodando_em(&builds) else { return };
    st.jogo_aberto.store(true, Ordering::SeqCst);
    st.registrar("o jogo já estava aberto");
    // a pessoa acabou de abrir esta janela: não minimiza sozinha, mas dorme se ela minimizar
    st.sono.jogo_abriu(pid, false, false);
    let app = app.clone();
    std::thread::spawn(move || {
        sistema::esperar(pid);
        let st = app.state::<App>();
        st.jogo_aberto.store(false, Ordering::SeqCst);
        st.registrar("o jogo fechou");
        sono::jogo_fechou(&app, 0);
    });
}

/// Sem o WebView2 (Windows 10 antigo ou "limpo") não há janela: explica numa caixa nativa, no idioma
/// do Windows, e abre a página oficial da Microsoft. O launcher não baixa nem executa o instalador.
const WEBVIEW2: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

fn avisar_sem_webview(detalhe: &str) {
    let id = Estado::carregar().idioma.unwrap_or_else(|| idioma::do_windows().to_string());
    let r = rfd::MessageDialog::new()
        .set_title("vblank.lab")
        .set_level(rfd::MessageLevel::Warning)
        .set_description(format!("{}\n\n{WEBVIEW2}\n\n{detalhe}", idioma::webview(&id)).trim_end())
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();
    if r == rfd::MessageDialogResult::Yes {
        let _ = std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", WEBVIEW2]).spawn();
    }
}

/// DLL plantada na pasta do launcher não carrega: daqui em diante o Windows só procura em System32. As DLLs ligadas na
/// carga (antes do main) ficam por conta do flag de link `/DEPENDENTLOADFLAG:0x800` (app/build.rs).
#[cfg(windows)]
fn restringir_dlls() {
    use windows::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
}
#[cfg(not(windows))]
fn restringir_dlls() {}

fn main() {
    restringir_dlls();
    if tauri::webview_version().is_err() {
        return avisar_sem_webview("");
    }
    let Some(unica) = sistema::Unica::tomar(&vblank_core::estado::pasta_config().to_string_lossy()) else {
        return; // o launcher que já estava aberto veio para a frente
    };
    if let Ok(exe) = std::env::current_exe() {
        // logo depois de uma troca, o exe antigo ainda pode estar fechando: tenta por alguns segundos
        std::thread::spawn(move || {
            for _ in 0..20 {
                atualizar::limpar_velho(&exe);
                if !exe.with_extension("exe.old").exists() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        });
    }
    let app = App { estado: Mutex::new(Estado::carregar()), unica: Mutex::new(Some(unica)), ..Default::default() };
    let r = tauri::Builder::default()
        .manage(app)
        .setup(|a| {
            let h = a.handle().clone();
            if let Some(u) = a.state::<App>().unica.lock().unwrap().as_ref() {
                u.ao_chamar(move || {
                    if let Some(j) = h.get_webview_window("main") {
                        let _ = (j.unminimize(), j.show(), j.set_focus());
                    }
                });
            }
            // aberto de longe (tarefa agendada, acesso remoto) o Windows pode deixar a janela atrás das outras e o
            // primeiro Enter cai no menu Iniciar: pede a frente. Se o Windows negar, nada acontece.
            // (num relançamento no meio de uma partida, --reaberto, não rouba o foco do jogo)
            if !sono::reaberto() {
                if let Some(j) = a.get_webview_window("main") {
                    let _ = j.set_focus();
                }
            }
            adotar_jogo_aberto(a.handle());
            sono::ligar(a.handle());
            vigiar_atualizacoes(a.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inicial,
            conferir,
            mudar_raiz,
            escolher_dump,
            usar_dump_padrao,
            criar_pasta,
            abrir,
            baixar_build,
            jogar_agora,
            definir,
            menu_visto,
            log_texto,
            log_js,
            abrir_comunidade,
            atualizar_launcher,
            abertura,
            procurar_build
        ])
        .run(tauri::generate_context!());
    if let Err(e) = r {
        avisar_sem_webview(&e.to_string());
    }
}

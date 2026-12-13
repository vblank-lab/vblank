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
use vblank_core::padroes;
use vblank_core::personalizado::{self, Escolhas};
use vblank_core::{registro, relatorio, suporte, atualizar, espaco, idioma, instalacao, jogar, manifesto, pastas, perfis, sistema, Erro};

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
    arquivo: Mutex<registro::Arquivo>,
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
        // limpa aqui, uma vez: o que está no disco e na tela já pode ser mostrado a quem ajuda
        let linha = format!("{} {}", agora(), limpador().limpar(msg.as_ref()));
        let raiz = raiz_de(&self.estado.lock().unwrap());
        let logs = raiz.join("logs");
        self.arquivo.lock().unwrap().gravar((pastas::criada(&raiz) && logs.is_dir()).then_some(&logs), linha.clone());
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

fn limpador() -> &'static registro::Limpador {
    static L: OnceLock<registro::Limpador> = OnceLock::new();
    L.get_or_init(registro::Limpador::deste_pc)
}

/// O PC numa lista curta: vai no começo do registro e no relatório.
fn pc() -> serde_json::Value {
    let g = gpu().unwrap_or_default();
    let m = vblank_core::memoria::ler();
    serde_json::json!({
        "windows": sistema::windows_versao(),
        "placa": g.nome, "placa_id": g.id, "driver": g.driver, "vram_mb": g.vram_mb, "integrada": g.integrada,
        "dxr": g.dxr, "barreiras": g.barreiras, "outras_placas": g.outras,
        "processador": sistema::cpu().nome, "nucleos": sistema::nucleos(), "ram_mb": sistema::ram_mb(),
        "memoria_limite_mb": m.map(|m| m.limite_mb), "memoria_em_uso_mb": m.map(|m| m.em_uso_mb),
        "paginacao": m.map(|m| format!("{:?}", m.paginacao).to_lowercase()),
    })
}

fn registrar_pc(app: &App) {
    let p = pc();
    let t = |k: &str| match &p[k] { serde_json::Value::Null => "desconhecido".into(), v => v.as_str().map_or_else(|| v.to_string(), str::to_string) };
    app.registrar(format!("PC: {}; {} (driver {}, {} MB, DXR {}, {}); {} com {} núcleos; RAM {} MB", t("windows"), t("placa"), t("driver"), t("vram_mb"), t("dxr"), t("placa_id"), t("processador"), t("nucleos"), t("ram_mb")));
    app.registrar(format!("memória: {} de {} MB pedidos, paginação {}", t("memoria_em_uso_mb"), t("memoria_limite_mb"), t("paginacao")));
}

/// O aviso de erro do próprio launcher (pânico) também fica no registro, mesmo com a janela morta.
fn registrar_panico(app: &AppHandle) {
    let app = app.clone();
    let antes = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        let (app, texto) = (app.clone(), format!("ERRO do launcher: {i}"));
        // noutra linha de execução: a que caiu pode estar segurando uma das travas do registro
        std::thread::spawn(move || app.state::<App>().registrar(texto));
        std::thread::sleep(std::time::Duration::from_millis(150));
        antes(i);
    }));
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
    static PC_DITO: AtomicBool = AtomicBool::new(false);
    if !PC_DITO.swap(true, Ordering::SeqCst) {
        registrar_pc(&app);
        let logs = raiz_de(&e).join("logs");
        match registro::podar(&logs) {
            0 => {}
            n => app.registrar(format!("{n} logs velhos do jogo apagados (ficam os {} últimos)", registro::LOGS_DO_JOGO)),
        }
    }
    let _ = absorver_mudancas(&app, &raiz_de(&e));
    e = app.estado.lock().unwrap().clone();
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
    /// placa e processador de agora, e o padrão que já deixamos escolhido para eles
    detectado: vblank_core::padroes::Detectado,
    /// as mudanças da pessoa no F10 foram guardadas em Personalizado e o aviso falta
    guardado: bool,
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
    mod_menu_ligado: bool,
    otimizacoes_extras: bool,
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
    pastas::refazer(&raiz);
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
    let recomendado = g.as_ref().map(|g| padroes::recomendar(&hardware_atual(&raiz), g.vram_mb, sistema::nucleos())).unwrap_or("leve");
    let preparo = liberados().map(|p| (p, jogar::motivo(&raiz, &versao, p, &placa)));
    let mut preparo: std::collections::BTreeMap<&'static str, jogar::Motivo> = preparo.collect();
    {
        let hw = hardware_atual(&raiz);
        let chave = personalizado::chave_cache(&escolhas_atuais(&e, &hw));
        preparo.insert(perfis::PERSONALIZADO, jogar::motivo(&raiz, &versao, &chave, &placa));
    }
    let hw = hardware_atual(&raiz);
    let mut detectado = vblank_core::padroes::detectado(&hw, &sistema::cpu(), g.as_ref().map_or(0, |g| g.outras), e.placa_vista.as_deref(), &placa_id(g.as_ref()));
    if detectado.trocou {
        if let Some(antes) = &e.personalizado {
            detectado.escolhas_voltaram = personalizado::normalizar(&hw, antes) != *antes;
        }
    }
    Conferencia {
        preparo,
        detectado,
        guardado: e.guardado_aviso,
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
        mod_menu_ligado: !e.mod_menu_desligado,
        otimizacoes_extras: e.otimizacoes_extras.unwrap_or(true),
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
    let pers = perfil == perfis::PERSONALIZADO;
    if !pers && !perfis::IDS.contains(&perfil.as_str()) {
        return Err(ErroUi { codigo: "perfis".into(), detalhe: perfil });
    }
    if !pers && !perfis::disponivel(&perfil) {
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
    // o que a pessoa mudou no F10 desde a última vez vale mais que a escolha da tela: vira Personalizado
    let raiz0 = raiz_de(&st.estado.lock().unwrap().clone());
    let perfil = if absorver_mudancas(&st, &raiz0) { perfis::PERSONALIZADO.to_string() } else { perfil };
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
    let hw_agora = hardware_atual(&raiz);
    let fsr4 = g.as_ref().map(|g| g.fsr4).unwrap_or(false);
    let vram_mb = g.as_ref().map(|g| g.vram_mb).unwrap_or(0);
    let fabricante = g.as_ref().map(|g| g.fabricante).unwrap_or(0);
    let placa = jogar::com_contexto(&g.as_ref().map(sistema::Gpu::marca).unwrap_or_default(), &sistema::contexto());
    // Personalizado: o ambiente, o console e as linhas do settings.ini vêm das escolhas da pessoa (conferidas de novo
    // contra a placa e os arquivos de agora); cada combinação que muda os shaders tem a sua marca de "preparado".
    let aplicado = if perfil == perfis::PERSONALIZADO { Some(aplicar_personalizado(&st, &build, &raiz)?) } else { None };
    preparar_ini(&st, &build, &raiz, &jogo, &perfil, g.as_ref(), aplicado.as_ref())?;
    let marca_perfil = aplicado.as_ref().map(|a| a.chave_cache.clone()).unwrap_or_else(|| perfil.clone());
    let aq = jogar::aquecimento(&raiz, &versao_build, &marca_perfil, &placa);
    let motivo = jogar::motivo(&raiz, &versao_build, &marca_perfil, &placa);
    let mod_menu = perfis::menu_na_build(&build) && !st.estado.lock().unwrap().mod_menu_desligado;
    let dred = st.estado.lock().unwrap().dred_proximo;
    let pedido = |aquecer| jogar::Pedido { build: &build, jogo_exe: &jogo, raiz: &raiz, perfil: &perfil, fsr4, hw: Some(&hw_agora), mod_menu, dred, threads: sistema::nucleos(), ram_mb: sistema::ram_mb(), fabricante, vram_mb, aquecer };
    // confere tudo e já cria o processo do aquecimento (ou do jogo) aqui, para o erro voltar à interface
    let selo = carimbo();
    let primeiro = jogar::iniciar_com(&pedido(aq == jogar::Aquecimento::Aquecer), &chaves(), &selo, aplicado.as_ref())?;
    if aq == jogar::Aquecimento::Aquecer {
        st.aquecendo.store(true, Ordering::SeqCst);
    }
    *st.outra_placa.lock().unwrap() = None;
    let nome_placa = g.map(|g| g.nome).unwrap_or_default();
    conferir_placa(app, jogar::arquivo_log(&raiz, aq == jogar::Aquecimento::Aquecer, &selo), nome_placa.clone());
    if aq != jogar::Aquecimento::Pronto {
        let _ = jogar::marcar_comeco(&raiz, &versao_build, &marca_perfil, &placa);
        seguir_shaders(app, jogar::arquivo_log(&raiz, aq == jogar::Aquecimento::Aquecer, &selo));
    }
    st.registrar(format!("JOGAR: perfil {perfil}, build {versao_build}, shaders {aq:?}, motivo {motivo:?}, placa {placa}"));
    if let Some(a) = &aplicado {
        st.registrar(format!("personalizado: console {}, settings.ini {:?}, chave do cache {}", a.console, a.ini, a.chave_cache));
    }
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
            fechar_rodada(&st, &log, "preparo", if ok { 0 } else { -1 }, &versao_build, &perfil);
            if ok {
                let _ = jogar::marcar_aquecido(&raiz, &versao_build, &marca_perfil, &placa);
            } else {
                registrar_fim(&st, &log);
            }
            st.aquecendo.store(false, Ordering::SeqCst);
            avisar(&app2, "aquecendo", false);
            let p = jogar::Pedido { build: &build, jogo_exe: &jogo, raiz: &raiz, perfil: &perfil, fsr4, hw: Some(&hw_agora), mod_menu, dred, threads: sistema::nucleos(), ram_mb: sistema::ram_mb(), fabricante, vram_mb, aquecer: false };
            let selo = carimbo();
            log = jogar::arquivo_log(&raiz, false, &selo);
            match jogar::iniciar_com(&p, &chaves(), &selo, aplicado.as_ref()) {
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
            let _ = jogar::marcar_aquecido(&raiz, &versao_build, &marca_perfil, &placa);
        }
        st.jogo_aberto.store(false, Ordering::SeqCst);
        st.registrar(format!("jogo fechou (código {codigo})"));
        // o relatório de falhas do driver liga só na abertura seguinte a um fechamento com erro
        st.estado.lock().unwrap().dred_proximo = jogar::dred_depois(codigo);
        st.salvar();
        if codigo != 0 {
            registrar_fim(&st, &log);
        }
        sono::jogo_fechou(&app2, codigo);
        fechar_rodada(&st, &log, "jogo", codigo, &versao_build, &perfil);
        mandar_relatorios(&app2);
    });
    Ok(Jogada { aquecimento: aq, motivo })
}

/// A placa e os arquivos da NVIDIA de agora, para o Personalizado.
fn hardware_atual(raiz: &Path) -> personalizado::Hardware {
    let g = gpu();
    let dlss = instalacao::pasta_atual(&raiz.join("builds")).map(|b| b.join("bin").join("dlss")).unwrap_or_default();
    let hw = personalizado::hardware(g.as_ref().map_or(0, |g| g.fabricante), g.as_ref().map_or("", |g| g.nome.as_str()), g.as_ref().is_some_and(|g| g.fsr4), &dlss);
    let extras = st_extras().unwrap_or(true);
    personalizado::Hardware { integrada: g.as_ref().is_some_and(|g| g.integrada), sem_rt: g.as_ref().is_some_and(|g| g.d3d12 && g.dxr == 0), vram_mb: g.as_ref().map_or(0, |g| g.vram_mb), extras, ..hw }
}

/// As escolhas guardadas (ou as padrão, partindo do perfil recomendado), conferidas contra a placa de agora.
fn escolhas_atuais(e: &Estado, hw: &personalizado::Hardware) -> Escolhas {
    let partir = if e.perfil.as_deref().is_some_and(|p| p == "fiel") { "fiel" } else { "leve" };
    personalizado::normalizar(hw, &e.personalizado.clone().unwrap_or_else(|| Escolhas::padrao(partir)))
}

fn aplicar_personalizado(st: &App, build: &Path, raiz: &Path) -> Result<personalizado::Aplicado, Erro> {
    let hw = hardware_atual(raiz);
    let e = escolhas_atuais(&st.estado.lock().unwrap(), &hw);
    let perfis_json = std::fs::read_to_string(build.join("perfis.json")).map_err(|_| Erro::novo("build_corrompida", "sem perfis.json"))?;
    personalizado::aplicar(&perfis::Perfis::de_texto(&perfis_json)?, &hw, &e)
}

/// O settings.ini do larp com o padrão do perfil: só grava quando o padrão muda (primeira vez, outro perfil ou
/// qualidade, outra placa, "voltar ao recomendado"). O que a pessoa muda no F10 entre uma gravação e outra nunca é
/// sobrescrito ao abrir de novo (`absorver_mudancas` o guarda antes).
fn preparar_ini(st: &App, build: &Path, raiz: &Path, jogo: &Path, perfil: &str, g: Option<&sistema::Gpu>, aplicado: Option<&personalizado::Aplicado>) -> Result<(), Erro> {
    let hw = hardware_atual(raiz);
    let perfis_json = std::fs::read_to_string(build.join("perfis.json")).map_err(|_| Erro::novo("build_corrompida", "sem perfis.json"))?;
    let perfis = perfis::Perfis::de_texto(&perfis_json)?;
    let Some(pasta) = personalizado::pasta_do_titulo_ou_nova(&raiz.join("saves"), jogo) else {
        st.registrar("settings.ini: a pasta do título ainda não existe; o jogo abre nos padrões do larp".to_string());
        return Ok(());
    };
    let extra = st.estado.lock().unwrap().pers_extra.clone();
    let desejado = jogar::ini_desejado(perfil, g.is_some_and(|g| g.fsr4), Some(&hw), &perfis, aplicado, &extra)?;
    let ctx = vblank_core::f10::contexto(perfil, &desejado);
    let (igual, anterior) = {
        let e = st.estado.lock().unwrap();
        (e.ini_contexto == ctx && pasta.join("settings.ini").is_file(), e.ini_base.clone())
    };
    if igual {
        return Ok(()); // nada mudou no padrão: o que a pessoa ajustou no jogo fica como está
    }
    let plano = vblank_core::f10::plano(&desejado, &anterior);
    vblank_core::f10::gravar(&pasta, &plano)?;
    {
        let mut e = st.estado.lock().unwrap();
        e.ini_base = plano.iter().map(|(k, v)| (k.clone(), vblank_core::f10::normalizar_valor(v))).collect();
        e.ini_contexto = ctx;
    }
    st.salvar();
    st.registrar(format!("settings.ini: {} linhas gravadas para {perfil}", plano.len()));
    Ok(())
}

/// A pessoa mudou algo no F10 do jogo: o que difere do que o launcher gravou vai para o Personalizado (e, em Fiel ou
/// Leve, o launcher passa para ele). Chamado ao abrir e antes de jogar.
fn absorver_mudancas(st: &App, raiz: &Path) -> bool {
    let mut e = st.estado.lock().unwrap();
    if e.ini_contexto.is_empty() {
        return false;
    }
    let Some(pasta) = personalizado::pasta_do_titulo(&raiz.join("saves")) else { return false };
    if !pasta.join("settings.ini").is_file() {
        return false;
    }
    let mud = vblank_core::f10::comparar(&vblank_core::f10::pares_da_pasta(&pasta), &e.ini_base);
    if mud.is_empty() {
        return false;
    }
    // o perfil do qual o arquivo foi gravado (e não o que a pessoa acabou de escolher na tela)
    let atual = perfis::migrar(e.ini_contexto.split(':').next().unwrap_or("leve")).unwrap_or("leve");
    let virou = atual != perfis::PERSONALIZADO;
    let mut esc = e.personalizado.clone().unwrap_or_else(|| Escolhas::padrao(if atual == "fiel" { "fiel" } else { "leve" }));
    if virou {
        esc.partir_de = if atual == "fiel" { "fiel".into() } else { "leve".into() };
        e.perfil = Some(perfis::PERSONALIZADO.into());
        e.guardado_aviso = true;
    }
    for (k, v) in &mud {
        if personalizado::aplicar_mudanca_rapida(&mut esc, k, v) {
            e.pers_extra.remove(k);
        } else {
            e.pers_extra.insert(k.clone(), v.clone());
        }
        e.ini_base.insert(k.clone(), v.clone());
    }
    e.personalizado = Some(esc);
    drop(e);
    st.salvar();
    st.registrar(format!("F10: a pessoa mudou {} ajustes no jogo; guardados em Personalizado", mud.len()));
    virou
}

/// A escolha da pessoa para "Otimizações do motor" (`None`: ligadas).
fn st_extras() -> Option<bool> {
    ESTADO_EXTRAS.get().and_then(|m| *m.lock().unwrap())
}
static ESTADO_EXTRAS: OnceLock<Mutex<Option<bool>>> = OnceLock::new();

/// Liga ou desliga as otimizações do motor; a escolha vale na próxima abertura do jogo.
#[tauri::command]
fn otimizacoes_extras_ligar(app: State<App>, ligado: bool) {
    app.estado.lock().unwrap().otimizacoes_extras = Some(ligado);
    *ESTADO_EXTRAS.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(ligado);
    app.salvar();
}

/// Liga ou desliga o menu de mods do jogo (`LARP_MOD_MENU=1`; só vale em build que o traz).
#[tauri::command]
fn mod_menu_ligar(app: State<App>, ligado: bool) {
    app.estado.lock().unwrap().mod_menu_desligado = !ligado;
    app.salvar();
}

/// O aviso de "guardamos em Personalizado" foi mostrado.
#[tauri::command]
fn guardado_visto(app: State<App>) {
    app.estado.lock().unwrap().guardado_aviso = false;
    app.salvar();
}

/// A placa em que o jogo vai abrir, no formato que o launcher guarda ("VVVV:DDDD"; vazio: não deu para ler).
fn placa_id(g: Option<&sistema::Gpu>) -> String {
    g.map(|g| g.id.clone()).unwrap_or_default()
}

/// A pessoa viu o aviso de placa nova (ou é a primeira vez): guarda esta placa como a vista.
#[tauri::command]
fn placa_vista(app: State<App>) {
    let id = placa_id(gpu().as_ref());
    app.estado.lock().unwrap().placa_vista = Some(id);
    app.salvar();
}

/// A tela do Personalizado: linhas, opções (apagadas com o motivo), avisos. `escolhas` vazio = as guardadas.
#[tauri::command]
fn personalizado_painel(app: State<App>, escolhas: Option<Escolhas>) -> personalizado::Painel {
    let e = app.estado.lock().unwrap().clone();
    let hw = hardware_atual(&raiz_de(&e));
    let atuais = escolhas.unwrap_or_else(|| escolhas_atuais(&e, &hw));
    personalizado::painel(&hw, &atuais)
}

/// Guarda as escolhas (já conferidas) e devolve a tela com elas. Uma linha rápida que a pessoa mudou aqui vale mais do
/// que a que ela tinha mudado no jogo (a avançada guardada para a mesma chave sai).
#[tauri::command]
fn personalizado_salvar(app: State<App>, escolhas: Escolhas) -> personalizado::Painel {
    let raiz = raiz_de(&app.estado.lock().unwrap());
    let hw = hardware_atual(&raiz);
    let p = personalizado::painel(&hw, &escolhas);
    {
        let mut e = app.estado.lock().unwrap();
        let antes = e.personalizado.clone().unwrap_or_else(|| Escolhas::padrao("leve"));
        let n = &p.escolhas;
        for (chave, mudou) in [
            ("upscaler", antes.upscaler != n.upscaler),
            ("upscaler_mode", antes.qualidade != n.qualidade),
            ("frame_rate", antes.fps != n.fps),
            ("frame_generation", antes.fg != n.fg),
            ("frame_generator", antes.gerador != n.gerador),
            ("resolution", antes.resolucao != n.resolucao),
            ("reflex", antes.reflex != n.reflex),
            ("antilag2", antes.antilag2 != n.antilag2),
        ] {
            if mudou {
                e.pers_extra.remove(chave);
            }
        }
        e.personalizado = Some(p.escolhas.clone());
    }
    app.salvar();
    p
}

/// As opções avançadas (as linhas do F10 do jogo) no que a tela precisa: o valor de agora, a nossa recomendação, o
/// que a pessoa mudou e se a placa tem ray tracing.
#[derive(Serialize)]
struct Avancadas {
    atual: std::collections::BTreeMap<String, String>,
    recomendado: std::collections::BTreeMap<String, String>,
    mudados: Vec<String>,
    sem_rt: bool,
}

fn avancadas_de(app: &App) -> Avancadas {
    let e = app.estado.lock().unwrap().clone();
    let raiz = raiz_de(&e);
    let hw = hardware_atual(&raiz);
    let esc = escolhas_atuais(&e, &hw);
    let perfis = perfis::Perfis::de_texto(include_str!("../../dados/perfis.json")).expect("perfis.json do repositório");
    // a recomendação é o que o perfil de partida manda para esta placa, sem o que a pessoa guardou por cima
    let recomendado = personalizado::aplicar(&perfis, &hw, &esc)
        .ok()
        .and_then(|a| jogar::ini_desejado(perfis::PERSONALIZADO, hw.fsr4, Some(&hw), &perfis, Some(&a), &Default::default()).ok())
        .unwrap_or_default();
    let mut atual = recomendado.clone();
    for (k, v) in &e.pers_extra {
        atual.insert(k.clone(), v.clone());
    }
    Avancadas { atual, recomendado, mudados: e.pers_extra.keys().cloned().collect(), sem_rt: hw.sem_rt }
}

#[tauri::command]
fn personalizado_avancadas(app: State<App>) -> Avancadas {
    avancadas_de(&app)
}

/// Uma opção avançada: `valor` vazio ou igual à recomendação volta a linha ao recomendado.
#[tauri::command]
fn personalizado_definir(app: State<App>, chave: String, valor: Option<String>) -> Avancadas {
    let rec = avancadas_de(&app).recomendado;
    {
        let mut e = app.estado.lock().unwrap();
        match valor.filter(|v| !v.is_empty()) {
            Some(v) if rec.get(&chave).map(|r| vblank_core::f10::normalizar_valor(r)) != Some(vblank_core::f10::normalizar_valor(&v)) && !(rec.get(&chave).is_none() && vblank_core::f10::normalizar_valor(&v) == "default") => {
                e.pers_extra.insert(chave, v);
            }
            _ => {
                e.pers_extra.remove(&chave);
            }
        }
        // mexeu nas avançadas: o perfil passa a ser o Personalizado
        if e.personalizado.is_none() {
            e.personalizado = Some(Escolhas::padrao("leve"));
        }
    }
    app.salvar();
    avancadas_de(&app)
}

/// "Voltar ao recomendado": uma linha avançada (`chave`) ou tudo (sem chave: as rápidas e as avançadas).
#[tauri::command]
fn personalizado_voltar(app: State<App>, chave: Option<String>) -> personalizado::Painel {
    let raiz = raiz_de(&app.estado.lock().unwrap());
    let hw = hardware_atual(&raiz);
    {
        let mut e = app.estado.lock().unwrap();
        match chave {
            Some(k) => {
                e.pers_extra.remove(&k);
            }
            None => {
                e.pers_extra.clear();
                let partir = e.personalizado.as_ref().map_or("leve", |p| if p.partir_de == "fiel" { "fiel" } else { "leve" }).to_string();
                e.personalizado = Some(Escolhas::padrao(&partir));
            }
        }
    }
    app.salvar();
    let e = app.estado.lock().unwrap().clone();
    personalizado::painel(&hw, &escolhas_atuais(&e, &hw))
}

/// O jogo fechou com erro: as últimas linhas do log dele vão para o registro que a pessoa vê em Detalhes.
fn registrar_fim(st: &App, log: &Path) {
    for l in jogar::fim_do_log(log, 12) {
        st.registrar(format!("  jogo: {l}"));
    }
    st.registrar(format!("log completo: {}", log.display()));
}

/// Fim de uma abertura do jogo: o resumo vai para o registro e, só com o aceite da pessoa, um relatório entra na fila.
fn fechar_rodada(st: &App, log: &Path, tipo: &str, codigo: i32, build: &str, perfil: &str) {
    let r = registro::Resumo::do_log(log);
    for l in r.linhas() {
        st.registrar(l);
    }
    let e = st.estado.lock().unwrap().clone();
    let aceito = e.instalacao.clone().filter(|_| e.ajudar == Some(true));
    let pers = perfil == perfis::PERSONALIZADO;
    let v = relatorio::montar(
        &relatorio::Dados {
            instalacao: aceito.as_deref().unwrap_or(""),
            build,
            idioma: &e.idioma.clone().unwrap_or_else(|| idioma::do_windows().to_string()),
            perfil,
            ajustes: serde_json::json!({ "escolhas": e.personalizado.filter(|_| pers), "jogo": pers.then_some(&e.pers_extra), "otimizacoes": e.otimizacoes_extras, "menu_desligado": e.mod_menu_desligado }),
            pc: pc(),
            tipo,
            codigo,
            resumo: &r,
            // partida sem nenhum erro: o resumo basta
            fim_do_log: if codigo == 0 && r.erros.is_empty() { vec![] } else { jogar::fim_do_log(log, 80) },
        },
        limpador(),
    );
    let p = relatorio::pasta();
    // sem o aceite, a partida fica só neste PC, para a pessoa mandar com uma mensagem se quiser
    let guardou = relatorio::guardar_partida(&p, &v).and_then(|()| if aceito.is_some() { relatorio::guardar(&p, &carimbo(), &v) } else { Ok(()) });
    if let Err(x) = guardou {
        st.registrar(format!("relatório: {x}"));
    }
}

fn url_relatorios() -> Option<String> {
    var_dev("VBLANK_RELATORIOS_URL").or_else(|| relatorio::URL.map(str::to_string))
}

/// Manda o que espera na fila, em segundo plano. Sem aceite ou sem serviço, nada acontece.
fn mandar_relatorios(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        static UM_POR_VEZ: Mutex<()> = Mutex::new(());
        let _um = UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        let st = app.state::<App>();
        let Some(url) = url_relatorios().filter(|_| st.estado.lock().unwrap().ajudar == Some(true)) else { return };
        match relatorio::enviar(&relatorio::pasta(), &url, politica()) {
            Ok(0) => {}
            Ok(n) => st.registrar(format!("{n} relatório(s) enviado(s). Obrigado!")),
            Err(e) => st.registrar(format!("relatório: fica para depois ({e})")),
        }
    });
}

#[derive(Serialize)]
struct Ajuda {
    /// o serviço existe: só então o convite e a chave aparecem
    disponivel: bool,
    resposta: Option<bool>,
    ultimo: Option<String>,
    /// a última partida, guardada só neste PC: o que iria junto com uma mensagem
    partida: Option<String>,
}

#[tauri::command]
fn ajuda(app: State<App>) -> Ajuda {
    Ajuda { disponivel: url_relatorios().is_some(), resposta: app.estado.lock().unwrap().ajudar, ultimo: relatorio::ultimo(&relatorio::pasta()), partida: relatorio::partida(&relatorio::pasta()).and_then(|v| serde_json::to_string_pretty(&v).ok()) }
}

/// Resposta ao convite (ou a chave em Detalhes). Recusar apaga o que esperava.
#[tauri::command]
fn ajudar(app: AppHandle, st: State<App>, sim: bool) {
    {
        let mut e = st.estado.lock().unwrap();
        e.ajudar = Some(sim);
        if sim && !e.instalacao.as_deref().is_some_and(relatorio::id_ok) {
            e.instalacao = Some(relatorio::sortear_id());
        }
    }
    st.salvar();
    st.registrar(if sim { "relatórios: a pessoa aceitou mandar" } else { "relatórios: desligados" });
    if sim {
        mandar_relatorios(&app);
    } else {
        relatorio::esvaziar(&relatorio::pasta());
    }
}

/// Apaga do servidor tudo o que veio desta instalação e começa outro número.
#[tauri::command]
async fn ajuda_apagar(app: AppHandle) -> R<()> {
    tauri::async_runtime::spawn_blocking(move || -> R<()> {
        let st = app.state::<App>();
        relatorio::esvaziar(&relatorio::pasta());
        let id = st.estado.lock().unwrap().instalacao.clone();
        if let (Some(url), Some(id)) = (url_relatorios(), id) {
            relatorio::apagar_no_servidor(&url, &id, politica())?;
        }
        let _ = std::fs::remove_file(relatorio::pasta().join("ultimo.json"));
        {
            let mut e = st.estado.lock().unwrap();
            e.instalacao = (e.ajudar == Some(true)).then(relatorio::sortear_id);
        }
        st.salvar();
        st.registrar("relatórios apagados do servidor");
        Ok(())
    })
    .await
    .map_err(|e| ErroUi { codigo: "interno".into(), detalhe: e.to_string() })?
}

/// "Fale com a gente": manda a mensagem e devolve o código dela.
#[tauri::command]
async fn suporte_enviar(app: AppHandle, tipo: String, texto: String, junto: bool) -> R<String> {
    tauri::async_runtime::spawn_blocking(move || -> R<String> {
        let st = app.state::<App>();
        let url = url_relatorios().ok_or_else(|| ErroUi { codigo: "rede".into(), detalhe: "sem serviço".into() })?;
        let e = {
            let mut e = st.estado.lock().unwrap();
            if !e.instalacao.as_deref().is_some_and(relatorio::id_ok) {
                e.instalacao = Some(relatorio::sortear_id());
            }
            e.clone()
        };
        st.salvar();
        let raiz = raiz_de(&e);
        let p = suporte::Pedido {
            instalacao: e.instalacao.as_deref().unwrap_or_default(),
            tipo: &tipo,
            texto: &texto,
            build: &instalacao::pasta_atual(&raiz.join("builds")).and_then(|b| b.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default(),
            idioma: &e.idioma.clone().unwrap_or_else(|| idioma::do_windows().to_string()),
            placa: &gpu().unwrap_or_default().nome,
            partida: relatorio::partida(&relatorio::pasta()).filter(|_| junto),
        };
        let codigo = suporte::enviar(&p, limpador(), &url, politica())?;
        st.registrar(format!("mensagem enviada: {codigo}"));
        Ok(codigo)
    })
    .await
    .map_err(|e| ErroUi { codigo: "interno".into(), detalhe: e.to_string() })?
}

/// As mensagens que saíram deste PC, com as respostas. Quem nunca escreveu não gera pedido nenhum.
#[tauri::command]
async fn suporte_respostas(app: AppHandle) -> R<Vec<suporte::Mensagem>> {
    tauri::async_runtime::spawn_blocking(move || -> R<_> {
        let id = app.state::<App>().estado.lock().unwrap().instalacao.clone();
        let (Some(url), Some(id)) = (url_relatorios(), id) else { return Ok(vec![]) };
        Ok(suporte::respostas(&id, &url, politica())?)
    })
    .await
    .map_err(|e| ErroUi { codigo: "interno".into(), detalhe: e.to_string() })?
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

static PODE_REABRIR: AtomicBool = AtomicBool::new(false);

/// A despedida da tela de atualização acabou: pode fechar e reabrir.
#[tauri::command]
fn pode_reabrir() {
    PODE_REABRIR.store(true, Ordering::SeqCst);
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
        atualizar::trocar(&exe, &novo)?;
        // já está trocado. A tela termina de se despedir e avisa (`pode_reabrir`); se ela não responder, reabre assim mesmo
        PODE_REABRIR.store(false, Ordering::SeqCst);
        passo(app, "atualizando", versao.clone(), 1, 1);
        let desde = std::time::Instant::now();
        while !PODE_REABRIR.load(Ordering::SeqCst) && desde.elapsed().as_secs() < 25 {
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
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
    let estado0 = Estado::carregar();
    *ESTADO_EXTRAS.get_or_init(|| Mutex::new(None)).lock().unwrap() = estado0.otimizacoes_extras;
    let app = App { estado: Mutex::new(estado0), unica: Mutex::new(Some(unica)), ..Default::default() };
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
            registrar_panico(a.handle());
            adotar_jogo_aberto(a.handle());
            mandar_relatorios(a.handle());
            sono::ligar(a.handle());
            vigiar_atualizacoes(a.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inicial,
            pode_reabrir,
            placa_vista,
            guardado_visto,
            mod_menu_ligar,
            otimizacoes_extras_ligar,
            conferir,
            mudar_raiz,
            escolher_dump,
            usar_dump_padrao,
            criar_pasta,
            abrir,
            baixar_build,
            jogar_agora,
            definir,
            personalizado_painel,
            personalizado_salvar,
            personalizado_voltar,
            personalizado_avancadas,
            personalizado_definir,
            menu_visto,
            log_texto,
            log_js,
            ajuda,
            ajudar,
            ajuda_apagar,
            suporte_enviar,
            suporte_respostas,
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

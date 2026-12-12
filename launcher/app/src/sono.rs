//! Com o jogo na tela, o launcher sai do caminho: minimiza, solta o céu (WebGL) e suspende o WebView2, para
//! a memória da placa e a RAM ficarem com o jogo. Quando o jogo fecha, ou a pessoa reabre a janela, volta.
//!
//! Uma thread só decide tudo (`vigiar`), em Rust: ela continua com o WebView2 suspenso, ou até morto.
//! Não corta working set na marra e nunca mexe na janela do jogo: só olha se ela existe.

use crate::{App, Erro};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{ProcessFailedEventHandler, TrySuspendCompletedHandler};
use windows::core::{Interface, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
pub struct Sono {
    thread: OnceLock<std::thread::Thread>,
    /// pid do jogo (não do aquecimento); 0 = nenhum
    pid: AtomicU32,
    /// partida aberta por esta janela que ainda não foi minimizada sozinha
    minimizar: AtomicBool,
    /// primeira vez: o jogo monta shaders com a contagem aparecendo aqui
    primeira: AtomicBool,
    /// contagem de shaders em andamento no jogo
    preparando: AtomicBool,
    estado: Mutex<Estado>,
}

#[derive(Default)]
struct Estado {
    dormindo: bool,
    /// como o jogo fechou, enquanto a tela dormia
    fim: Option<i32>,
    /// para a tela que acabou de (re)começar
    fim_ao_abrir: Option<i32>,
    morto: Morte,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Morte {
    #[default]
    Nao,
    /// só a página caiu: recarrega
    Pagina,
    /// o navegador inteiro caiu: só reabrindo o launcher
    Navegador,
}

fn sono(app: &AppHandle) -> &Sono {
    &app.state::<App>().inner().sono
}

impl Sono {
    /// Reavalia agora (a janela mudou, o jogo abriu ou fechou).
    pub fn cutucar(&self) {
        if let Some(t) = self.thread.get() {
            t.unpark();
        }
    }
    pub fn jogo_abriu(&self, pid: u32, minimizar: bool, primeira: bool) {
        self.preparando.store(false, SeqCst);
        self.primeira.store(primeira, SeqCst);
        self.minimizar.store(minimizar, SeqCst);
        self.pid.store(pid, SeqCst);
        self.cutucar();
    }
    pub fn preparando(&self, sim: bool) {
        self.preparando.store(sim, SeqCst);
    }
    pub fn fim_ao_abrir(&self) -> Option<i32> {
        self.estado.lock().unwrap().fim_ao_abrir.take()
    }
    pub fn guardar_fim(&self, codigo: i32) {
        self.estado.lock().unwrap().fim_ao_abrir = Some(codigo);
    }
}

/// Manda um evento para a tela, menos quando ela dorme: um evento acordaria o WebView2 ou ficaria na fila.
pub fn avisar(app: &AppHandle, evento: &str, dados: impl Serialize + Clone) {
    let e = sono(app).estado.lock().unwrap();
    if !e.dormindo {
        let _ = app.emit(evento, dados);
    }
}

/// O jogo fechou. Se a tela dorme, ela recebe o aviso ao acordar.
pub fn jogo_fechou(app: &AppHandle, codigo: i32) {
    let s = sono(app);
    s.pid.store(0, SeqCst);
    {
        let mut e = s.estado.lock().unwrap();
        if e.dormindo || e.morto != Morte::Nao {
            e.fim = Some(codigo);
        } else {
            let _ = app.emit("jogo_fim", codigo);
        }
    }
    s.cutucar();
}

fn janela(app: &AppHandle) -> Option<(WebviewWindow, HWND)> {
    let j = app.get_webview_window("main")?;
    let h = HWND(j.hwnd().ok()?.0 as *mut _);
    Some((j, h))
}

static INICIO: OnceLock<Instant> = OnceLock::new();

/// Este launcher foi reaberto por outro, porque o WebView2 caiu.
pub fn reaberto() -> bool {
    std::env::args().any(|a| a == "--reaberto")
}

/// Liga a vigilância. `--fim=<código>` chega de um launcher que se reabriu porque o WebView2 caiu.
pub fn ligar(app: &AppHandle) {
    let _ = INICIO.set(Instant::now());
    if let Some(c) = std::env::args().find_map(|a| a.strip_prefix("--fim=").and_then(|c| c.parse().ok())) {
        sono(app).guardar_fim(c);
    }
    if let Some((j, _)) = janela(app) {
        let a = app.clone();
        j.on_window_event(move |ev| {
            if matches!(ev, tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(_)) {
                sono(&a).cutucar();
            }
        });
        let a = app.clone();
        let _ = j.with_webview(move |w| unsafe {
            let Ok(core) = w.controller().CoreWebView2() else { return };
            let mut t = 0i64;
            let _ = core.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                    let mut k = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                    if let Some(args) = args {
                        args.ProcessFailedKind(&mut k)?;
                    }
                    // placa, áudio e afins o WebView2 reabre sozinho
                    let m = match k {
                        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => Morte::Navegador,
                        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => Morte::Pagina,
                        _ => return Ok(()),
                    };
                    let s = sono(&a);
                    let mut e = s.estado.lock().unwrap();
                    if e.morto != Morte::Navegador {
                        e.morto = m;
                    }
                    drop(e);
                    a.state::<App>().registrar(format!("o WebView2 caiu ({})", if m == Morte::Pagina { "página" } else { "navegador" }));
                    s.cutucar();
                    Ok(())
                })),
                &mut t,
            );
        });
    }
    let a = app.clone();
    let t = std::thread::spawn(move || vigiar(&a));
    let _ = sono(app).thread.set(t.thread().clone());
}

fn vigiar(app: &AppHandle) {
    let st = app.state::<App>();
    let s = sono(app);
    let mut visivel_desde: Option<Instant> = None;
    let mut minimizei = false; // fomos nós, não a pessoa
    let mut jogo_em_foco = false; // o jogo era a janela da frente na última olhada
    let mut escondida = false; // minimizada sem dormir
    let mut falhas = 0;
    let mut pid_antes = 0;
    loop {
        let pid = s.pid.load(SeqCst);
        if pid != pid_antes && pid != 0 {
            (visivel_desde, jogo_em_foco) = (None, false);
        }
        pid_antes = pid;
        let Some((j, h)) = janela(app) else {
            std::thread::park_timeout(Duration::from_millis(500));
            continue;
        };
        let iconica = unsafe { IsIconic(h) }.as_bool();
        let (dormindo, morto) = {
            let e = s.estado.lock().unwrap();
            (e.dormindo, e.morto)
        };
        if pid != 0 {
            jogo_em_foco = pid_da_frente() == pid;
            // "na tela" = a janela do jogo está visível há um instante e ele não está contando shaders
            visivel_desde = if tem_janela(pid) { visivel_desde.or(Some(Instant::now())) } else { None };
            let espera = Duration::from_secs(if s.primeira.load(SeqCst) { 15 } else { 2 });
            let na_tela = visivel_desde.is_some_and(|t| t.elapsed() >= espera) && !s.preparando.load(SeqCst);
            if na_tela && s.minimizar.swap(false, SeqCst) && !iconica {
                minimizei = true;
                unsafe {
                    // se a frente é de outro (o jogo, por exemplo), não ativa nada; se ainda é nossa,
                    // o Windows passa o foco para a janela seguinte, que é a do jogo
                    let _ = ShowWindowAsync(h, if GetForegroundWindow() == h { SW_MINIMIZE } else { SW_SHOWMINNOACTIVE });
                }
            } else if iconica && !dormindo && falhas < 5 {
                if dormir(app, &j) {
                    falhas = 0;
                } else {
                    falhas += 1;
                }
                continue;
            }
        } else {
            visivel_desde = None;
            falhas = 0;
            if (dormindo || minimizei) && iconica && !st.jogo_aberto.load(SeqCst) {
                trazer(h, jogo_em_foco);
                minimizei = false;
                // espera a janela voltar antes de acordar a página
                for _ in 0..20 {
                    if !unsafe { IsIconic(h) }.as_bool() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        }
        let iconica = unsafe { IsIconic(h) }.as_bool();
        if !iconica {
            minimizei = minimizei && pid != 0 && !dormindo; // a pessoa reabriu: a próxima vez é dela
            falhas = 0;
            if morto != Morte::Nao {
                reviver(app, &j, morto);
            } else if dormindo {
                acordar(app, &j);
            }
        }
        // minimizada sem jogo (baixando, por exemplo): continua trabalhando, mas para de desenhar
        if iconica != escondida && !s.estado.lock().unwrap().dormindo {
            escondida = iconica;
            let _ = j.with_webview(move |w| unsafe {
                let _ = w.controller().SetIsVisible(!iconica);
            });
        }
        // sem jogo não há o que vigiar: dorme até alguém cutucar
        match pid {
            0 => std::thread::park_timeout(Duration::from_secs(3600)),
            _ => std::thread::park_timeout(Duration::from_millis(if dormindo { 1000 } else { 300 })),
        }
    }
}

/// Solta o céu, esconde e suspende o WebView2. A janela tem de estar minimizada.
fn dormir(app: &AppHandle, j: &WebviewWindow) -> bool {
    let _ = app.emit("dormir", ());
    // encolhe a página enquanto ela ainda desenha, para o WebView2 largar as superfícies do tamanho da janela
    let _ = j.with_webview(|w| unsafe {
        let _ = w.controller().SetBounds(RECT { left: 0, top: 0, right: 1, bottom: 1 });
    });
    std::thread::sleep(Duration::from_millis(400)); // tempo de a página soltar o WebGL
    let s = sono(app);
    s.estado.lock().unwrap().dormindo = true;
    let (tx, rx) = std::sync::mpsc::channel();
    let pediu = j.with_webview(move |w| unsafe {
        let tx2 = tx.clone();
        let r = (|| {
            let c = w.controller();
            c.SetIsVisible(false)?; // sem isto o TrySuspend recusa (ERROR_INVALID_STATE)
            let core: ICoreWebView2_3 = c.CoreWebView2()?.cast()?;
            // já baixa o nível de memória do WebView2 sozinho; a Microsoft pede para não misturar os dois
            core.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(move |r, ok| {
                let _ = tx2.send(r.is_ok() && ok);
                Ok(())
            })))
        })();
        if r.is_err() {
            let _ = tx.send(false);
        }
    });
    let ok = pediu.is_ok() && rx.recv_timeout(Duration::from_secs(5)).unwrap_or(false);
    if s.estado.lock().unwrap().morto != Morte::Nao {
        return true; // caiu no meio: não há o que suspender
    }
    if ok {
        app.state::<App>().registrar("jogo na tela: launcher suspenso");
    } else {
        acordar(app, j); // volta ao normal e tenta de novo daqui a pouco
        std::thread::sleep(Duration::from_secs(2));
    }
    ok
}

fn acordar(app: &AppHandle, j: &WebviewWindow) {
    let h = janela(app).map(|(_, h)| h.0 as isize);
    let _ = j.with_webview(move |w| unsafe {
        let c = w.controller();
        let mut r = RECT::default();
        if h.is_some_and(|h| GetClientRect(HWND(h as *mut _), &mut r).is_ok()) && r.right > 0 {
            let _ = c.SetBounds(r);
        }
        if let Ok(core) = c.CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_3>()) {
            let _ = core.Resume();
        }
        let _ = c.SetIsVisible(true);
    });
    let mut e = sono(app).estado.lock().unwrap();
    e.dormindo = false;
    let _ = app.emit("acordar", sono(app).preparando.load(SeqCst));
    if let Some(c) = e.fim.take() {
        let _ = app.emit("jogo_fim", c);
    }
}

/// O WebView2 morreu. Com a janela minimizada isso não importa (nem chegamos aqui); aberta, volta.
fn reviver(app: &AppHandle, j: &WebviewWindow, morto: Morte) {
    let st = app.state::<App>();
    let fim = {
        let mut e = sono(app).estado.lock().unwrap();
        e.morto = Morte::Nao;
        e.dormindo = false;
        e.fim.take()
    };
    if morto == Morte::Pagina {
        if let Some(c) = fim {
            sono(app).guardar_fim(c);
        }
        let _ = j.with_webview(|w| unsafe {
            let c = w.controller();
            let _ = c.SetIsVisible(true);
            let _ = c.CoreWebView2().and_then(|c| c.Reload());
        });
        // a página nova nasce sem o foco do teclado, e sem ele o controle também não responde
        std::thread::sleep(Duration::from_millis(1500));
        if janela(app).is_some_and(|(_, h)| unsafe { GetForegroundWindow() } == h) {
            let _ = j.with_webview(|w| unsafe {
                let _ = w.controller().MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            });
        }
        return;
    }
    // caiu de novo logo depois de reabrir: insistir viraria um pisca-pisca
    if reaberto() && INICIO.get().is_some_and(|i| i.elapsed().as_secs() < 30) {
        crate::avisar_sem_webview("");
        app.exit(1);
        return;
    }
    st.registrar("reabrindo o launcher");
    let r: Result<(), Erro> = (|| {
        let mut c = std::process::Command::new(std::env::current_exe()?);
        c.arg("--reaberto");
        if let Some(f) = fim {
            c.arg(format!("--fim={f}"));
        }
        drop(st.unica.lock().unwrap().take());
        c.spawn()?; // o jogo continua: o launcher novo o encontra aberto
        Ok(())
    })();
    if let Err(e) = r {
        st.registrar(format!("não reabriu: {e}"));
    }
    app.exit(0);
}

/// O jogo fechou: a janela volta. Só fica com o foco se quem estava na frente era o próprio jogo;
/// se a pessoa está em outro programa, volta atrás dele.
fn trazer(h: HWND, com_foco: bool) {
    unsafe {
        if com_foco {
            let _ = ShowWindowAsync(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
        } else {
            let frente = GetForegroundWindow();
            let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE);
            let no_topo = GetWindowLongW(frente, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
            if !frente.is_invalid() && frente != h && !no_topo {
                let _ = SetWindowPos(h, Some(frente), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        }
    }
}

fn pid_da_frente() -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut p)) };
    p
}

/// O processo tem uma janela de verdade, visível? (só olha, não manda nada para ela)
fn tem_janela(pid: u32) -> bool {
    struct Busca(u32, bool);
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
        let b = unsafe { &mut *(l.0 as *mut Busca) };
        let (mut p, mut r) = (0, RECT::default());
        unsafe {
            GetWindowThreadProcessId(h, Some(&mut p));
            if p == b.0 && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && GetWindowRect(h, &mut r).is_ok() && r.right - r.left >= 320 && r.bottom - r.top >= 200 {
                b.1 = true;
                return false.into();
            }
        }
        true.into()
    }
    let mut b = Busca(pid, false);
    let _ = unsafe { EnumWindows(Some(cada), LPARAM(&mut b as *mut _ as isize)) };
    b.1
}

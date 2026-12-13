//! Placa de vídeo (DXGI + D3D12), FSR 4 e núcleos. Nada disso sai da máquina.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct Gpu {
    pub nome: String,
    pub fabricante: u32,
    pub vram_mb: u64,
    pub integrada: bool,
    /// D3D12 com nível de recurso 12_0 ou mais
    pub d3d12: bool,
    /// nível de ray tracing (DXR): 0 = nenhum, 10 = 1.0, 11 = 1.1
    pub dxr: u32,
    pub driver: String,
    /// fabricante e modelo, como o Windows numera ("1002:73FF")
    pub id: String,
    pub fsr4: bool,
    /// "enhanced barriers", que o larp exige (`None`: o Windows não sabe dizer)
    pub barreiras: Option<bool>,
    /// quantas outras placas o jogo poderia usar neste PC
    pub outras: usize,
}

impl Gpu {
    /// A placa e a versão do driver, para saber se algo mudou desde o último preparo (vazio: não deu para ler).
    /// A versão é relida: o driver pode ter sido trocado com o launcher aberto.
    pub fn marca(&self) -> String {
        match driver_de(&self.id).or_else(|| Some(self.driver.clone())).filter(|d| !d.is_empty() && !self.id.is_empty()) {
            Some(d) => format!("{} {d}", self.id),
            None => String::new(),
        }
    }
}

/// Quem está rodando o launcher: a conta do Windows (só um resumo, sem o nome) e se está como administrador.
/// O cache de shaders do driver de vídeo é por conta e por nível de permissão: mudar qualquer um dos dois
/// faz o driver refazer tudo. Vazio: não deu para ler.
pub fn contexto() -> String {
    let conta = std::env::var("USERNAME").unwrap_or_default();
    if conta.is_empty() {
        return String::new();
    }
    let mut h: u32 = 0x811c9dc5;
    for b in conta.to_lowercase().bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    format!("u{h:08x}e{}", u8::from(e_administrador()))
}

#[cfg(windows)]
fn e_administrador() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut e = TOKEN_ELEVATION::default();
        let mut n = 0u32;
        let ok = GetTokenInformation(token, TokenElevation, Some(std::ptr::from_mut(&mut e).cast()), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok();
        let _ = CloseHandle(token);
        ok && e.TokenIsElevated != 0
    }
}
#[cfg(not(windows))]
fn e_administrador() -> bool {
    false
}

pub const AMD: u32 = 0x1002;
pub const NVIDIA: u32 = 0x10DE;
pub const INTEL: u32 = 0x8086;

/// FSR 4 existe nesta placa? Regra do projeto: AMD RDNA2 ou mais nova
/// (Radeon RX 6000/7000/9000 e as integradas Radeon 6xxM/7xxM/8xxM).
pub fn fsr4_disponivel(fabricante: u32, nome: &str) -> bool {
    if fabricante != AMD {
        return false;
    }
    let n = nome.to_ascii_uppercase();
    let toks: Vec<&str> = n.split(|c: char| !c.is_ascii_alphanumeric()).filter(|t| !t.is_empty()).collect();
    for (i, t) in toks.iter().enumerate() {
        // "RX 6600M", "RX 7900 XTX", "RX 9070": número de 4 dígitos depois de RX
        if *t == "RX" {
            if let Some(num) = toks.get(i + 1) {
                let d: String = num.chars().take_while(|c| c.is_ascii_digit()).collect();
                if d.len() == 4 && matches!(d.as_bytes()[0], b'6' | b'7' | b'9') {
                    return true;
                }
            }
        }
        // integradas: "Radeon 680M", "Radeon 780M", "Radeon 890M"
        if t.len() == 4 && t.ends_with('M') && toks[..i].contains(&"RADEON") {
            if matches!(t.as_bytes()[0], b'6' | b'7' | b'8') && t[..3].chars().all(|c| c.is_ascii_digit()) {
                return true;
            }
        }
        // "RX6600" sem espaço
        if let Some(r) = t.strip_prefix("RX") {
            let d: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
            if d.len() == 4 && matches!(d.as_bytes()[0], b'6' | b'7' | b'9') {
                return true;
            }
        }
    }
    false
}

/// O processador: o nome que ele mesmo informa e o fabricante. Só para mostrar e para os testes; nenhuma escolha do
/// launcher depende dele (as correções do larp para processador Intel só agem quando a instrução falta).
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct Cpu {
    pub nome: String,
    /// "amd", "intel" ou "outro"
    pub fabricante: String,
}

/// Limpa o nome de marca do processador: tira "(R)", "(TM)", "CPU @ 3.40GHz" e espaços repetidos.
pub fn nome_curto_cpu(bruto: &str) -> String {
    let mut s = bruto.replace("(R)", "").replace("(TM)", "").replace("(tm)", "").replace("(r)", "");
    s = s.replace(" CPU ", " ");
    if let Some(i) = s.find(" @ ") {
        s.truncate(i);
    }
    for tira in ["Processor"] {
        s = s.replace(tira, "");
    }
    // "8-Core", "12-Core"...
    let palavras: Vec<&str> = s.split_whitespace().filter(|p| !p.ends_with("-Core")).collect();
    palavras.join(" ")
}

/// Fabricante a partir da sequência do `cpuid`.
pub fn fabricante_cpu(id: &str) -> &'static str {
    match id {
        "AuthenticAMD" => "amd",
        "GenuineIntel" => "intel",
        _ => "outro",
    }
}

#[cfg(target_arch = "x86_64")]
#[allow(unused_unsafe)] // `__cpuid` é segura nas versões novas do Rust e `unsafe` nas antigas
pub fn cpu() -> Cpu {
    use std::arch::x86_64::__cpuid;
    // SAFETY: `cpuid` existe em todo x86-64; as folhas 0 e 0x80000002..4 são padrão.
    unsafe {
        let r0 = __cpuid(0);
        let mut id = Vec::with_capacity(12);
        for r in [r0.ebx, r0.edx, r0.ecx] {
            id.extend_from_slice(&r.to_le_bytes());
        }
        let id = String::from_utf8_lossy(&id).to_string();
        let mut nome = Vec::with_capacity(48);
        if __cpuid(0x8000_0000).eax >= 0x8000_0004 {
            for leaf in 0x8000_0002..=0x8000_0004u32 {
                let r = __cpuid(leaf);
                for x in [r.eax, r.ebx, r.ecx, r.edx] {
                    nome.extend_from_slice(&x.to_le_bytes());
                }
            }
        }
        let bruto = String::from_utf8_lossy(&nome).trim_end_matches('\0').trim().to_string();
        Cpu { nome: nome_curto_cpu(&bruto), fabricante: fabricante_cpu(&id).to_string() }
    }
}
#[cfg(not(target_arch = "x86_64"))]
pub fn cpu() -> Cpu {
    Cpu::default()
}

/// Controle de jogo conectado (só informativo: o próprio jogo troca entre teclado/mouse e
/// controle em tempo real; o launcher nunca pede para escolher).
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Controle {
    Nenhum,
    Xbox,
    Playstation,
    Generico,
}

pub const SONY: u32 = 0x054C;
pub const MICROSOFT: u32 = 0x045E;

/// Classifica um dispositivo HID de jogo pelo fabricante.
pub fn tipo_controle(vendor: u32) -> Controle {
    match vendor {
        SONY => Controle::Playstation,
        MICROSOFT => Controle::Xbox,
        _ => Controle::Generico,
    }
}

/// Junta XInput (controles Xbox e compatíveis) com os HID de jogo (joystick/gamepad).
/// Prioridade: PlayStation (avisa da dica) > Xbox > genérico.
pub fn juntar_controles(xinput: bool, hids: &[u32]) -> Controle {
    let tipos: Vec<Controle> = hids.iter().map(|v| tipo_controle(*v)).collect();
    if tipos.contains(&Controle::Playstation) {
        Controle::Playstation
    } else if xinput || tipos.contains(&Controle::Xbox) {
        Controle::Xbox
    } else if !tipos.is_empty() {
        Controle::Generico
    } else {
        Controle::Nenhum
    }
}

#[cfg(windows)]
pub fn controle() -> Controle {
    use windows::Win32::UI::Input::XboxController::{XInputGetState, XINPUT_STATE};
    use windows::Win32::UI::Input::*;
    let mut xinput = false;
    for i in 0..4u32 {
        let mut st = XINPUT_STATE::default();
        if unsafe { XInputGetState(i, &mut st) } == 0 {
            xinput = true;
        }
    }
    let mut hids = Vec::new();
    unsafe {
        let mut n = 0u32;
        let tam = std::mem::size_of::<RAWINPUTDEVICELIST>() as u32;
        if GetRawInputDeviceList(None, &mut n, tam) == 0 && n > 0 {
            let mut lista = vec![RAWINPUTDEVICELIST::default(); n as usize];
            let lidos = GetRawInputDeviceList(Some(lista.as_mut_ptr()), &mut n, tam);
            if lidos != u32::MAX {
                for d in lista.iter().take(lidos as usize) {
                    if d.dwType != RIM_TYPEHID {
                        continue;
                    }
                    let mut info = RID_DEVICE_INFO { cbSize: std::mem::size_of::<RID_DEVICE_INFO>() as u32, ..Default::default() };
                    let mut sz = info.cbSize;
                    let r = GetRawInputDeviceInfoW(d.hDevice, RIDI_DEVICEINFO, Some(&mut info as *mut _ as *mut _), &mut sz);
                    if r == u32::MAX || r == 0 {
                        continue;
                    }
                    let h = info.Anonymous.hid;
                    // página 1 (Generic Desktop), uso 4 = joystick, 5 = gamepad
                    if h.usUsagePage == 1 && (h.usUsage == 4 || h.usUsage == 5) {
                        hids.push(h.dwVendorId);
                    }
                }
            }
        }
    }
    juntar_controles(xinput, &hids)
}

#[cfg(not(windows))]
pub fn controle() -> Controle {
    Controle::Nenhum
}

/// Programas que criam uma cópia virtual do controle. O jogo esconde a cópia sozinho;
/// o launcher só avisa, para ninguém estranhar o controle aparecer duas vezes.
pub const ESPELHOS: [(&str, &str); 3] = [("ds4windows.exe", "DS4Windows"), ("steam.exe", "Steam"), ("dsx.exe", "DSX")];

/// Dos nomes de processo, quais são espelhos de controle (nome bonito, sem repetir).
pub fn espelhos_em<'a>(processos: impl IntoIterator<Item = &'a str>) -> Vec<&'static str> {
    let mut v = Vec::new();
    for p in processos {
        let p = p.to_ascii_lowercase();
        for (exe, nome) in ESPELHOS {
            if p == exe && !v.contains(&nome) {
                v.push(nome);
            }
        }
    }
    v
}

/// Processos abertos: (pid, nome do exe).
#[cfg(windows)]
fn processos() -> Vec<(u32, String)> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut nomes = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return Vec::new() };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let fim = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                nomes.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..fim])));
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    nomes
}

#[cfg(windows)]
pub fn espelhos() -> Vec<&'static str> {
    espelhos_em(processos().iter().map(|(_, n)| n.as_str()))
}

/// Algum processo rodando de dentro de `pasta`? É o jogo aberto por um launcher que já foi fechado:
/// sem isto, o launcher reaberto trocaria a build debaixo dele ou abriria um segundo jogo.
#[cfg(windows)]
pub fn rodando_em(pasta: &std::path::Path) -> Option<u32> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::*;
    let alvo = std::fs::canonicalize(pasta).ok()?;
    processos().into_iter().filter(|(_, n)| n.eq_ignore_ascii_case("larp.exe")).map(|(pid, _)| pid).find(|pid| unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, *pid) else { return false };
        let mut buf = vec![0u16; 32768];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        ok && std::fs::canonicalize(String::from_utf16_lossy(&buf[..n as usize])).is_ok_and(|p| p.starts_with(&alvo))
    })
}

/// Espera um processo que não é filho nosso terminar.
#[cfg(windows)]
pub fn esperar(pid: u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::*;
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(h, INFINITE);
            let _ = CloseHandle(h);
        }
    }
}

/// Trava de "um launcher por vez" (por usuário e por pasta de configuração). Enquanto existir, uma
/// segunda cópia só traz a primeira para a frente e fecha.
#[cfg(windows)]
pub struct Unica {
    trava: windows::Win32::Foundation::HANDLE,
    chamar: windows::Win32::Foundation::HANDLE,
}
#[cfg(windows)]
unsafe impl Send for Unica {}

#[cfg(windows)]
impl Unica {
    /// `None` = já há outro launcher aberto (e ele foi chamado para a frente).
    pub fn tomar(chave: &str) -> Option<Self> {
        use windows::core::HSTRING;
        use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
        use windows::Win32::System::Threading::*;
        use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
        let id = &crate::hash::sha256_bytes(chave.to_lowercase().as_bytes())[..16];
        unsafe {
            let chamar = CreateEventW(None, false, false, &HSTRING::from(format!("Local\\vblank.lab-chamar-{id}"))).ok()?;
            let trava = CreateMutexW(None, false, &HSTRING::from(format!("Local\\vblank.lab-{id}"))).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = SetEvent(chamar);
                let _ = (CloseHandle(trava), CloseHandle(chamar));
                return None;
            }
            Some(Unica { trava, chamar })
        }
    }

    /// Chama `f` toda vez que uma segunda cópia for aberta. Roda numa thread própria.
    pub fn ao_chamar(&self, f: impl Fn() + Send + 'static) {
        use windows::Win32::Foundation::{DuplicateHandle, DUPLICATE_SAME_ACCESS, HANDLE, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::*;
        let mut h = HANDLE::default();
        if unsafe { DuplicateHandle(GetCurrentProcess(), self.chamar, GetCurrentProcess(), &mut h, 0, false, DUPLICATE_SAME_ACCESS) }.is_err() {
            return;
        }
        let h = h.0 as isize;
        std::thread::spawn(move || while unsafe { WaitForSingleObject(HANDLE(h as *mut _), INFINITE) } == WAIT_OBJECT_0 {
            f();
        });
    }
}

#[cfg(windows)]
impl Drop for Unica {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        unsafe {
            let _ = CloseHandle(self.trava);
            let _ = CloseHandle(self.chamar);
        }
    }
}

#[cfg(not(windows))]
pub fn espelhos() -> Vec<&'static str> {
    Vec::new()
}

/// RAM instalada que o Windows enxerga, em MB.
#[cfg(windows)]
pub fn ram_mb() -> Option<u64> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m) }.ok()?;
    (m.ullTotalPhys > 0).then_some(m.ullTotalPhys >> 20)
}

#[cfg(not(windows))]
pub fn ram_mb() -> Option<u64> {
    None
}

/// Versão do Windows como a pessoa a conhece: "Windows 11 25H2 (26200.7019)". Vazio: não deu para ler.
#[cfg(windows)]
pub fn windows_versao() -> String {
    use windows::core::{w, PCWSTR};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
    let chave = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let texto = |v: PCWSTR| {
        let mut b = [0u16; 64];
        let mut n = std::mem::size_of_val(&b) as u32;
        unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, chave, v, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) }.ok().ok()?;
        Some(String::from_utf16_lossy(&b[..(n as usize / 2).min(b.len())]).trim_end_matches('\0').to_string())
    };
    let mut ubr = 0u32;
    let mut n = 4u32;
    let _ = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, chave, w!("UBR"), RRF_RT_REG_DWORD, None, Some(&mut ubr as *mut u32 as *mut _), Some(&mut n)) };
    let Some(build) = texto(w!("CurrentBuild")) else { return String::new() };
    // o registro do Windows 11 ainda diz "Windows 10" no nome: o número da compilação é que vale
    let nome = if build.parse::<u32>().is_ok_and(|b| b >= 22000) { "Windows 11" } else { "Windows 10" };
    format!("{nome} {} ({build}.{ubr})", texto(w!("DisplayVersion")).unwrap_or_default()).replace("  ", " ")
}
#[cfg(not(windows))]
pub fn windows_versao() -> String {
    String::new()
}

pub fn nucleos() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
}

/// A mesma leitura que o larp usa para separar a pasta de cada driver.
#[cfg(windows)]
fn versao_do_driver(ad: &windows::Win32::Graphics::Dxgi::IDXGIAdapter1) -> Option<String> {
    use windows::core::Interface;
    let v = unsafe { ad.CheckInterfaceSupport(&windows::Win32::Graphics::Dxgi::IDXGIDevice::IID) }.ok()? as u64;
    Some(format!("{}.{}.{}.{}", v >> 48, (v >> 32) & 0xFFFF, (v >> 16) & 0xFFFF, v & 0xFFFF))
}

/// Versão de agora do driver da placa `id` (`Gpu::id`).
#[cfg(windows)]
fn driver_de(id: &str) -> Option<String> {
    use windows::Win32::Graphics::Dxgi::*;
    unsafe {
        let fab: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        (0..).map_while(|i| fab.EnumAdapters1(i).ok()).find_map(|ad| {
            let d = ad.GetDesc1().ok()?;
            (format!("{:04X}:{:04X}", d.VendorId, d.DeviceId) == id).then(|| versao_do_driver(&ad))?
        })
    }
}

#[cfg(not(windows))]
fn driver_de(_: &str) -> Option<String> {
    None
}

/// A placa em que o jogo vai abrir, escolhida como o larp escolhe (`create_host_device`): a primeira da ordem de
/// alto desempenho do Windows que faz D3D12 com "enhanced barriers". `None` em `barreiras`: o Windows daqui não
/// sabe dizer (o larp leva o D3D12 dele), então só a ordem conta.
fn escolher(placas: &[Gpu]) -> Option<usize> {
    let d3d12 = || placas.iter().enumerate().filter(|(_, g)| g.d3d12);
    d3d12().find(|(_, g)| g.barreiras != Some(false)).or_else(|| d3d12().next()).map(|(i, _)| i).or(if placas.is_empty() { None } else { Some(0) })
}

/// A placa que o jogo vai usar, com `outras` = quantas mais ele poderia usar.
pub fn gpu() -> Option<Gpu> {
    let placas = placas();
    let i = escolher(&placas)?;
    let outras = placas.iter().enumerate().filter(|(n, g)| *n != i && g.d3d12).count();
    Some(Gpu { outras, ..placas[i].clone() })
}

/// Todas as placas, na ordem de alto desempenho do Windows, sem o adaptador de software.
#[cfg(windows)]
fn placas() -> Vec<Gpu> {
    use windows::core::Interface;
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::*;

    let mut v: Vec<Gpu> = vec![];
    let mut vistas = vec![];
    unsafe {
        let Ok(fab) = CreateDXGIFactory1::<IDXGIFactory1>() else { return v };
        let fab6 = fab.cast::<IDXGIFactory6>().ok();
        for i in 0.. {
            let ad: IDXGIAdapter1 = match &fab6 {
                Some(f) => match f.EnumAdapterByGpuPreference(i, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE) {
                    Ok(a) => a,
                    Err(_) => break,
                },
                None => match fab.EnumAdapters1(i) {
                    Ok(a) => a,
                    Err(_) => break,
                },
            };
            let Ok(d) = ad.GetDesc1() else { continue };
            let luid = (d.AdapterLuid.HighPart, d.AdapterLuid.LowPart);
            if d.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 || vistas.contains(&luid) {
                continue;
            }
            vistas.push(luid);
            let fim = d.Description.iter().position(|&c| c == 0).unwrap_or(d.Description.len());
            let nome = String::from_utf16_lossy(&d.Description[..fim]).trim().to_string();
            let vram_mb = (d.DedicatedVideoMemory as u64) / (1024 * 1024);
            let mut g = Gpu {
                fsr4: fsr4_disponivel(d.VendorId, &nome),
                nome,
                id: format!("{:04X}:{:04X}", d.VendorId, d.DeviceId),
                fabricante: d.VendorId,
                vram_mb,
                integrada: vram_mb < 1024, // só vale se a placa não disser, logo abaixo
                driver: versao_do_driver(&ad).unwrap_or_default(),
                ..Default::default()
            };
            let mut dev: Option<ID3D12Device> = None;
            if let (Ok(()), Some(dev)) = (D3D12CreateDevice(&ad, D3D_FEATURE_LEVEL_12_0, &mut dev), &dev) {
                g.d3d12 = true;
                fn ler<T: Default>(dev: &ID3D12Device, o_que: D3D12_FEATURE) -> Option<T> {
                    let mut x = T::default();
                    unsafe { dev.CheckFeatureSupport(o_que, &mut x as *mut T as *mut _, std::mem::size_of::<T>() as u32) }.ok().map(|_| x)
                }
                if let Some(o) = ler::<D3D12_FEATURE_DATA_D3D12_OPTIONS5>(dev, D3D12_FEATURE_D3D12_OPTIONS5) {
                    g.dxr = o.RaytracingTier.0 as u32;
                }
                // integrada é a que divide a memória com o processador, mesmo com vários GB reservados na BIOS
                if let Some(a) = ler::<D3D12_FEATURE_DATA_ARCHITECTURE>(dev, D3D12_FEATURE_ARCHITECTURE) {
                    g.integrada = a.UMA.as_bool();
                }
                g.barreiras = ler::<D3D12_FEATURE_DATA_D3D12_OPTIONS12>(dev, D3D12_FEATURE_D3D12_OPTIONS12).map(|o| o.EnhancedBarriersSupported.as_bool());
            }
            v.push(g);
        }
    }
    v
}

#[cfg(not(windows))]
fn placas() -> Vec<Gpu> {
    vec![]
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn acha_espelhos_de_controle() {
        assert_eq!(espelhos_em(["explorer.exe", "Steam.exe", "DS4Windows.exe", "steam.exe"]), vec!["Steam", "DS4Windows"]);
        assert!(espelhos_em(["steamwebhelper.exe", "notepad.exe"]).is_empty());
    }
    #[test]
    fn fsr4_por_modelo() {
        assert!(fsr4_disponivel(AMD, "AMD Radeon RX 6600M"));
        assert!(fsr4_disponivel(AMD, "AMD Radeon RX 7900 XTX"));
        assert!(fsr4_disponivel(AMD, "AMD Radeon RX 9070 XT"));
        assert!(fsr4_disponivel(AMD, "AMD Radeon(TM) 780M"));
        assert!(fsr4_disponivel(AMD, "AMD Radeon 680M"));
        assert!(fsr4_disponivel(AMD, "Radeon RX6700XT"));
        assert!(!fsr4_disponivel(AMD, "AMD Radeon RX 5700 XT"));
        assert!(!fsr4_disponivel(AMD, "Radeon RX 580 Series"));
        assert!(!fsr4_disponivel(AMD, "AMD Radeon(TM) Graphics"));
        assert!(!fsr4_disponivel(NVIDIA, "NVIDIA GeForce RTX 4060"));
        assert!(!fsr4_disponivel(INTEL, "Intel(R) Arc(TM) A770"));
    }

    #[test]
    fn classifica_controles() {
        assert_eq!(juntar_controles(false, &[]), Controle::Nenhum);
        assert_eq!(juntar_controles(true, &[]), Controle::Xbox);
        assert_eq!(juntar_controles(false, &[MICROSOFT]), Controle::Xbox);
        assert_eq!(juntar_controles(false, &[SONY]), Controle::Playstation);
        assert_eq!(juntar_controles(true, &[SONY]), Controle::Playstation);
        assert_eq!(juntar_controles(false, &[0x057E]), Controle::Generico);
        let _ = controle(); // não pode quebrar na máquina real
    }

    #[test]
    fn nomes_de_processador_ficam_curtos() {
        assert_eq!(nome_curto_cpu("Intel(R) Xeon(R) CPU E5-2680 v4 @ 2.40GHz"), "Intel Xeon E5-2680 v4");
        assert_eq!(nome_curto_cpu("AMD Ryzen 7 5800X 8-Core Processor            "), "AMD Ryzen 7 5800X");
        assert_eq!(nome_curto_cpu("12th Gen Intel(R) Core(TM) i5-12400F"), "12th Gen Intel Core i5-12400F");
        assert_eq!((fabricante_cpu("AuthenticAMD"), fabricante_cpu("GenuineIntel"), fabricante_cpu("x")), ("amd", "intel", "outro"));
    }

    #[test]
    fn o_processador_deste_pc_tem_nome() {
        let c = cpu();
        assert!(!c.nome.is_empty() && ["amd", "intel", "outro"].contains(&c.fabricante.as_str()), "{c:?}");
    }

    #[test]
    #[cfg(windows)]
    fn detecta_alguma_placa() {
        // Na máquina de desenvolvimento sempre há uma; só confere que não quebra.
        if let Some(g) = gpu() {
            assert!(!g.nome.is_empty());
            let todas = placas();
            assert_eq!(g.outras, todas.iter().filter(|p| p.d3d12).count().saturating_sub(1));
            assert!(todas.iter().any(|p| p.id == g.id));
        }
    }

    /// PC com duas placas: a lista vem na ordem de alto desempenho do Windows, como para o larp.
    #[test]
    fn escolhe_a_mesma_placa_que_o_jogo() {
        let p = |nome: &str, vram_mb, integrada, barreiras| Gpu { nome: nome.into(), vram_mb, integrada, barreiras, d3d12: true, ..Default::default() };
        let nome = |v: &[Gpu]| escolher(v).map(|i| v[i].nome.clone()).unwrap_or_default();
        let (rtx, radeon) = (p("RTX 4060", 8188, false, Some(true)), p("Radeon 780M", 512, true, Some(true)));
        assert_eq!(nome(&[rtx.clone(), radeon.clone()]), "RTX 4060");
        // a integrada com mais memória reservada na BIOS do que a dedicada tem
        assert_eq!(nome(&[rtx.clone(), p("Radeon 890M", 16384, true, Some(true))]), "RTX 4060");
        // a dedicada com driver velho, que o larp pula
        assert_eq!(nome(&[p("GTX 1060", 6144, false, Some(false)), radeon.clone()]), "Radeon 780M");
        // duas dedicadas: vale a ordem do Windows, não a memória
        assert_eq!(nome(&[p("RTX 5070", 12288, false, Some(true)), p("RTX 3090", 24576, false, Some(true))]), "RTX 5070");
        // Windows 10: não há como saber das barreiras
        assert_eq!(nome(&[p("RTX 3060", 12288, false, None), p("UHD 770", 128, true, None)]), "RTX 3060");
        // sem D3D12 não serve; se nenhuma servir, a primeira aparece com o erro dela
        assert_eq!(nome(&[Gpu { d3d12: false, ..rtx.clone() }, radeon.clone()]), "Radeon 780M");
        assert_eq!(nome(&[p("GTX 1060", 6144, false, Some(false))]), "GTX 1060");
        assert_eq!((nome(&[Gpu { d3d12: false, ..rtx }]).as_str(), escolher(&[])), ("RTX 4060", None));
    }
}

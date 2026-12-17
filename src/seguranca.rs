//! As três proteções do Windows que os cracks de hypervisor pedem desligadas:
//! VBS (segurança baseada em virtualização), a exigência de driver assinado e o
//! Secure Boot. Ler não pede nada; mudar passa pelo aviso do Windows (UAC).
//!
//! - VBS: `hypervisorlaunchtype` no BCD e as chaves do Device Guard. O que havia
//!   antes fica em `seguranca-antes.json`, e religar devolve exatamente aquilo.
//! - Assinatura: o modo de teste (`testsigning`). Com o Secure Boot ligado o
//!   Windows recusa a mudança, então a tela pede o Secure Boot desligado antes.
//! - Secure Boot: o Windows não liga nem desliga. O que dá para fazer é reiniciar
//!   direto na tela da placa-mãe (`shutdown /r /fw`), onde a pessoa troca.
//!
//! Tudo vale depois de reiniciar. O BitLocker, se ligado, é suspenso por um
//! reinício antes de cada mudança: sem isso o PC pediria a chave de recuperação.
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// O que a tela mostra. `None` é "não deu para ler".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Estado {
    pub lido: bool,
    /// O VBS rodando agora.
    pub vbs: Option<bool>,
    /// O Windows exigindo driver assinado (sem modo de teste).
    pub assinatura: Option<bool>,
    pub modo_teste: bool,
    pub secure_boot: Option<bool>,
    /// Uma mudança feita nesta sessão do Windows que só vale ao reiniciar.
    pub reiniciar: bool,
    /// Uma mudança esperando o aviso do Windows.
    pub ocupado: bool,
    /// O resultado da última mudança.
    pub mensagem: String,
    /// O jogo com crack de hypervisor achado (vazio: nenhum).
    pub crack: String,
    /// O `VBS.cmd` do jogo já preparou o Windows.
    pub crack_preparado: bool,
}

impl Estado {
    /// Quantas das três estão desligadas.
    pub fn desligadas(&self) -> usize {
        [self.vbs, self.assinatura, self.secure_boot].iter().filter(|v| **v == Some(false)).count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mudanca {
    Vbs(bool),
    Assinatura(bool),
    /// Reinicia na tela da placa-mãe.
    Firmware,
    Reiniciar,
    /// Roda o `VBS.cmd` do jogo: `true` desfaz (Revert Changes).
    Crack(bool),
}

pub struct Seguranca {
    estado: Arc<Mutex<Estado>>,
    visto: Estado,
}

fn pasta() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine")
}

/// O instante do último boot, em segundos Unix, arredondado ao minuto.
fn boot() -> u64 {
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let ligado = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } / 1000;
    (agora.saturating_sub(ligado) + 30) / 60
}

/// A marca de "falta reiniciar": vale só para o boot em que foi escrita.
fn marca() -> PathBuf {
    pasta().join("seguranca-reiniciar.txt")
}

fn reiniciar_pendente() -> bool {
    let Ok(t) = std::fs::read_to_string(marca()) else { return false };
    let b: u64 = t.trim().parse().unwrap_or(0);
    let pendente = b.abs_diff(boot()) <= 1;
    if !pendente {
        let _ = std::fs::remove_file(marca());
    }
    pendente
}

/// `SystemCodeIntegrityInformation`: lê sem administrador.
fn integridade() -> Option<u32> {
    #[repr(C)]
    struct Info {
        tamanho: u32,
        opcoes: u32,
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn NtQuerySystemInformation(classe: u32, info: *mut Info, tamanho: u32, volta: *mut u32) -> i32;
    }
    let mut info = Info { tamanho: 8, opcoes: 0 };
    let r = unsafe { NtQuerySystemInformation(103, &mut info, 8, std::ptr::null_mut()) };
    (r >= 0).then_some(info.opcoes)
}

fn secure_boot() -> Option<bool> {
    use windows::Win32::System::Registry::*;
    use windows::core::w;
    let mut valor = 0u32;
    let mut tamanho = 4u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SYSTEM\\CurrentControlSet\\Control\\SecureBoot\\State"),
            w!("UEFISecureBootEnabled"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut valor as *mut u32).cast()),
            Some(&mut tamanho),
        )
    };
    r.is_ok().then_some(valor != 0)
}

fn powershell() -> PathBuf {
    let raiz = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    raiz.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe")
}

/// O VBS rodando, pelo WMI do Device Guard (2 = rodando).
fn vbs() -> Option<bool> {
    use std::os::windows::process::CommandExt;
    let saida = std::process::Command::new(powershell())
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "(Get-CimInstance -Namespace root\\Microsoft\\Windows\\DeviceGuard -ClassName Win32_DeviceGuard).VirtualizationBasedSecurityStatus",
        ])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    let n: u32 = String::from_utf8_lossy(&saida.stdout).trim().parse().ok()?;
    Some(n == 2)
}

pub fn ler() -> Estado {
    let ci = integridade();
    Estado {
        lido: true,
        vbs: vbs(),
        // Bit 0: integridade de código ligada. Bit 1: modo de teste.
        assinatura: ci.map(|o| o & 1 != 0 && o & 2 == 0),
        modo_teste: ci.is_some_and(|o| o & 2 != 0),
        secure_boot: secure_boot(),
        reiniciar: reiniciar_pendente(),
        ocupado: false,
        mensagem: String::new(),
        crack: crate::crack_hv::script_conhecido().map(|s| crate::crack_hv::nome_do_jogo(&s)).unwrap_or_default(),
        crack_preparado: crate::crack_hv::preparado(),
    }
}

/// O script que roda como administrador. Erros param o script e saem com 1.
pub fn script(m: Mudanca, backup: &str) -> String {
    let mut s = String::from(
        "$ErrorActionPreference = 'Stop'\n\
         function Bcd([string[]]$a) { $o = & bcdedit.exe @a 2>&1; if ($LASTEXITCODE -ne 0) { throw \"bcdedit $($a -join ' '): $o\" } }\n\
         # BitLocker ligado pede a chave de recuperação depois de mexer no boot: suspende por um reinício.\n\
         try { $v = Get-BitLockerVolume -MountPoint $env:SystemDrive; if ($v.ProtectionStatus -eq 'On') { Suspend-BitLocker -MountPoint $env:SystemDrive -RebootCount 1 | Out-Null } } catch {}\n",
    );
    s.push_str(&format!("$backup = '{}'\n", backup.replace('\'', "''")));
    s.push_str(
        "$dg = 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\DeviceGuard'\n\
         $hvci = \"$dg\\Scenarios\\HypervisorEnforcedCodeIntegrity\"\n\
         $lsa = 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Lsa'\n\
         function Ler($k, $n) { try { (Get-ItemProperty -Path $k -Name $n -ErrorAction Stop).$n } catch { $null } }\n\
         function Gravar($k, $n, $v) { if ($null -eq $v) { Remove-ItemProperty -Path $k -Name $n -ErrorAction SilentlyContinue } else { if (!(Test-Path $k)) { New-Item -Path $k -Force | Out-Null }; Set-ItemProperty -Path $k -Name $n -Value $v -Type DWord } }\n",
    );
    match m {
        Mudanca::Vbs(false) => s.push_str(
            "if (!(Test-Path $backup)) {\n\
               $t = (& bcdedit.exe /enum '{current}' | Select-String 'hypervisorlaunchtype\\s+(\\S+)').Matches | ForEach-Object { $_.Groups[1].Value }\n\
               @{ hypervisor = $t; vbs = (Ler $dg 'EnableVirtualizationBasedSecurity'); plataforma = (Ler $dg 'RequirePlatformSecurityFeatures'); hvci = (Ler $hvci 'Enabled'); lsa = (Ler $lsa 'LsaCfgFlags') } | ConvertTo-Json | Set-Content -Path $backup -Encoding UTF8\n\
             }\n\
             Bcd @('/set', '{current}', 'hypervisorlaunchtype', 'off')\n\
             Gravar $dg 'EnableVirtualizationBasedSecurity' 0\n\
             Gravar $hvci 'Enabled' 0\n\
             Gravar $lsa 'LsaCfgFlags' 0\n",
        ),
        Mudanca::Vbs(true) => s.push_str(
            "if (Test-Path $backup) {\n\
               $b = Get-Content $backup -Raw | ConvertFrom-Json\n\
               $t = if ($b.hypervisor) { $b.hypervisor } else { 'auto' }\n\
               Bcd @('/set', '{current}', 'hypervisorlaunchtype', $t)\n\
               Gravar $dg 'EnableVirtualizationBasedSecurity' $b.vbs\n\
               Gravar $dg 'RequirePlatformSecurityFeatures' $b.plataforma\n\
               Gravar $hvci 'Enabled' $b.hvci\n\
               Gravar $lsa 'LsaCfgFlags' $b.lsa\n\
               Remove-Item $backup\n\
             } else {\n\
               Bcd @('/set', '{current}', 'hypervisorlaunchtype', 'auto')\n\
               Gravar $dg 'EnableVirtualizationBasedSecurity' 1\n\
             }\n",
        ),
        Mudanca::Assinatura(exigir) => {
            s.push_str(&format!("Bcd @('/set', '{{current}}', 'testsigning', '{}')\n", if exigir { "off" } else { "on" }));
            if exigir {
                s.push_str("& bcdedit.exe /deletevalue nointegritychecks 2>&1 | Out-Null\n");
            }
        }
        Mudanca::Firmware => s.push_str("& shutdown.exe /r /fw /t 3\nif ($LASTEXITCODE -ne 0) { throw 'Esta placa-mãe não aceita reiniciar direto na configuração (UEFI).' }\n"),
        Mudanca::Reiniciar => s.push_str("& shutdown.exe /r /t 3\n"),
        // O crack não passa por aqui: roda o script do próprio jogo (`crack_hv::rodar`).
        Mudanca::Crack(_) => {}
    }
    s
}

/// Roda o script com o aviso do Windows e espera. `Err` traz o motivo.
fn como_administrador(m: Mudanca) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::*;
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let dir = pasta();
    let _ = std::fs::create_dir_all(&dir);
    let arquivo = dir.join("seguranca.ps1");
    let log = dir.join("seguranca.log");
    let backup = dir.join("seguranca-antes.json");
    let corpo = format!(
        "try {{\n{}\n}} catch {{ $_ | Out-String | Set-Content -Path '{}' -Encoding UTF8; exit 1 }}\nexit 0\n",
        script(m, &backup.to_string_lossy()),
        log.to_string_lossy().replace('\'', "''")
    );
    // Com BOM: o PowerShell 5 lê o arquivo sem BOM como ANSI e estraga os acentos.
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(corpo.as_bytes());
    std::fs::write(&arquivo, bytes).map_err(|e| format!("não consegui gravar o script: {e}"))?;
    let _ = std::fs::remove_file(&log);

    let file = HSTRING::from(powershell().as_os_str());
    let params = HSTRING::from(format!(
        "-NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\"",
        arquivo.display()
    ));
    let verb = HSTRING::from("runas");
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    let codigo = unsafe {
        crate::foco_trava::liberar();
        if ShellExecuteExW(&mut info).is_err() {
            return Err("o aviso do Windows foi recusado".into());
        }
        if info.hProcess.is_invalid() {
            return Err("o PowerShell não abriu".into());
        }
        let _ = WaitForSingleObject(info.hProcess, 120_000);
        let mut c = 1u32;
        let _ = GetExitCodeProcess(info.hProcess, &mut c);
        let _ = CloseHandle(info.hProcess);
        c
    };
    let _ = std::fs::remove_file(&arquivo);
    if codigo == 0 {
        return Ok(());
    }
    let motivo = std::fs::read_to_string(&log).unwrap_or_default();
    let motivo = motivo.trim_start_matches('\u{feff}').lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
    Err(if motivo.is_empty() { format!("falhou (código {codigo})") } else { motivo })
}

impl Seguranca {
    /// Lê em segundo plano: o WMI leva meio segundo e a tela não espera.
    pub fn new() -> Self {
        let me = Self { estado: Arc::new(Mutex::new(Estado::default())), visto: Estado::default() };
        me.atualizar();
        me
    }

    pub fn atualizar(&self) {
        let estado = self.estado.clone();
        std::thread::spawn(move || {
            let novo = ler();
            if let Ok(mut e) = estado.lock() {
                let mensagem = std::mem::take(&mut e.mensagem);
                let ocupado = e.ocupado;
                *e = Estado { mensagem, ocupado, ..novo };
            }
        });
    }

    /// O estado novo, se mudou desde a última vez.
    pub fn tomar(&mut self) -> Option<Estado> {
        let agora = self.estado.lock().ok()?.clone();
        (agora != self.visto).then(|| {
            self.visto = agora.clone();
            agora
        })
    }

    pub fn mudar(&self, m: Mudanca) {
        {
            let Ok(mut e) = self.estado.lock() else { return };
            if e.ocupado {
                return;
            }
            e.ocupado = true;
            e.mensagem = "Confirme no aviso do Windows…".into();
        }
        let estado = self.estado.clone();
        std::thread::spawn(move || {
            let r = match m {
                Mudanca::Crack(desfazer) => match crate::crack_hv::script_conhecido() {
                    Some(script) => crate::crack_hv::rodar(&script, desfazer),
                    None => Err("nenhum jogo com crack de hypervisor foi encontrado".into()),
                },
                _ => como_administrador(m),
            };
            if r.is_ok() && matches!(m, Mudanca::Vbs(_) | Mudanca::Assinatura(_) | Mudanca::Crack(_)) {
                let _ = std::fs::write(marca(), boot().to_string());
            }
            let mut novo = ler();
            novo.mensagem = match (&r, m) {
                (Err(e), _) => format!("Não mudou: {e}"),
                (Ok(()), Mudanca::Firmware) => "Reiniciando na configuração da placa-mãe…".into(),
                (Ok(()), Mudanca::Reiniciar) => "Reiniciando…".into(),
                (Ok(()), Mudanca::Crack(false)) => "Windows preparado pelo script do jogo. Reinicie o PC e abra o jogo.".into(),
                (Ok(()), Mudanca::Crack(true)) => "Desfeito o que o script do jogo mudou. Reinicie o PC para valer.".into(),
                (Ok(()), _) => "Feito. Reinicie o PC para valer.".into(),
            };
            if let Ok(mut e) = estado.lock() {
                *e = novo;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_sem_administrador() {
        let e = ler();
        assert!(e.lido);
        // Em qualquer Windows moderno a integridade de código responde.
        assert!(e.assinatura.is_some());
    }

    #[test]
    fn religar_o_vbs_volta_o_que_havia() {
        let s = script(Mudanca::Vbs(true), "C:\\x\\antes.json");
        assert!(s.contains("ConvertFrom-Json"));
        assert!(s.contains("Remove-Item $backup"));
        let d = script(Mudanca::Vbs(false), "C:\\x\\antes.json");
        // Guarda antes de mudar, e só a primeira vez.
        assert!(d.find("Set-Content -Path $backup").unwrap() < d.find("'hypervisorlaunchtype', 'off'").unwrap());
        assert!(d.contains("if (!(Test-Path $backup))"));
        let a = script(Mudanca::Assinatura(false), "x");
        assert!(a.contains("'testsigning', 'on'"));
        assert!(script(Mudanca::Firmware, "x").contains("/fw"));
    }
}

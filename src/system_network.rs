//! Native WLAN profiles stay in Windows; passwords never enter app preferences.
use windows::{
    core::{GUID, PCWSTR},
    Win32::{Foundation::*, NetworkManagement::WiFi::*},
};
#[derive(Clone, Debug)]
pub struct Network {
    pub interface: GUID,
    pub ssid: Vec<u8>,
    pub name: String,
    pub profile: String,
    pub signal: u32,
    pub connected: bool,
    pub auth: i32,
    pub cipher: i32,
    pub connectable: bool,
}
/// O começo do nome dos perfis que o Tungsten cria (ver `xml`).
const PREFIXO_DO_PERFIL: &str = "Vitrine-";
impl Network {
    /// O perfil salvo foi criado pelo Tungsten (e pode ser refeito por ele).
    pub fn perfil_nosso(&self) -> bool {
        self.profile.starts_with(PREFIXO_DO_PERFIL)
    }
    /// SENHA ERRADA NÃO PODE FICAR PRESA: o perfil é gravado antes de o Windows tentar,
    /// e com a senha errada a rede voltava como "Perfil salvo" e nunca mais pedia senha
    /// (sem Wi-Fi para quem usa o Tungsten como interface). O perfil nosso fora do ar
    /// pede de novo; vazio usa o salvo.
    pub fn needs_password(&self) -> bool {
        self.auth != DOT11_AUTH_ALGO_80211_OPEN.0
            && (self.profile.is_empty() || (self.perfil_nosso() && !self.connected))
    }
    /// O Tungsten sabe montar o perfil desta rede (aberta, WPA2-PSK ou WPA3-SAE com AES).
    fn montavel(&self) -> bool {
        (self.auth == DOT11_AUTH_ALGO_80211_OPEN.0 && self.cipher == DOT11_CIPHER_ALGO_NONE.0)
            || ([DOT11_AUTH_ALGO_RSNA_PSK.0, DOT11_AUTH_ALGO_WPA3_SAE.0].contains(&self.auth)
                && self.cipher == DOT11_CIPHER_ALGO_CCMP.0)
    }
    pub fn supported(&self) -> bool {
        self.connectable && (!self.profile.is_empty() || self.montavel())
    }
}
struct Client(HANDLE);
impl Client {
    fn new() -> Result<Self, String> {
        unsafe {
            let mut h = HANDLE::default();
            let mut v = 0;
            check(WlanOpenHandle(2, None, &mut v, &mut h))?;
            Ok(Self(h))
        }
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.0, None);
        }
    }
}
struct Memory<T>(*mut T);
impl<T> Drop for Memory<T> {
    fn drop(&mut self) {
        unsafe {
            WlanFreeMemory(self.0.cast());
        }
    }
}
fn check(code: u32) -> Result<(), String> {
    match code {
        0 => Ok(()),
        5 => Err("O Windows exige consentimento de localização para listar redes Wi-Fi.".into()),
        1062 => Err("O serviço Wi-Fi do Windows está parado.".into()),
        _ => Err(format!("Wi-Fi indisponível (código {code}).")),
    }
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
fn string(value: &[u16]) -> String {
    String::from_utf16_lossy(&value[..value.iter().position(|&c| c == 0).unwrap_or(value.len())])
}
pub fn list() -> Result<Vec<Network>, String> {
    unsafe {
        let client = Client::new()?;
        let mut ptr = std::ptr::null_mut();
        check(WlanEnumInterfaces(client.0, None, &mut ptr))?;
        let interfaces = Memory(ptr);
        if interfaces.0.is_null() {
            return Ok(vec![]);
        }
        let count = (*interfaces.0).dwNumberOfItems as usize;
        if count > 64 {
            return Err("Lista de adaptadores inválida".into());
        }
        let interfaces = std::slice::from_raw_parts((*interfaces.0).InterfaceInfo.as_ptr(), count);
        let mut rows = Vec::new();
        let mut primeiro_erro = None;
        for interface in interfaces {
            // Scan is asynchronous; the cached list is immediately useful. Refresh
            // repeats enumeration, without a permanent scan/poll loop while gaming.
            let _ = WlanScan(client.0, &interface.InterfaceGuid, None, None, None);
            let mut ptr = std::ptr::null_mut();
            /* UMA PLACA QUE RECUSA NÃO ESCONDE AS OUTRAS: o rádio desligado de um
             * adaptador USB (ou um virtual) fazia a lista inteira virar erro. */
            if let Err(e) = check(WlanGetAvailableNetworkList(
                client.0,
                &interface.InterfaceGuid,
                0,
                None,
                &mut ptr,
            )) {
                primeiro_erro.get_or_insert(e);
                continue;
            }
            let networks = Memory(ptr);
            if networks.0.is_null() {
                continue;
            }
            let count = (*networks.0).dwNumberOfItems as usize;
            if count > 4096 {
                return Err("Lista de redes inválida".into());
            }
            for n in std::slice::from_raw_parts((*networks.0).Network.as_ptr(), count) {
                let len = n.dot11Ssid.uSSIDLength as usize;
                if len == 0 || len > 32 {
                    continue;
                }
                let ssid = n.dot11Ssid.ucSSID[..len].to_vec();
                rows.push(Network {
                    interface: interface.InterfaceGuid,
                    name: String::from_utf8_lossy(&ssid).into_owned(),
                    ssid,
                    profile: string(&n.strProfileName),
                    signal: n.wlanSignalQuality,
                    connected: n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                    auth: n.dot11DefaultAuthAlgorithm.0,
                    cipher: n.dot11DefaultCipherAlgorithm.0,
                    connectable: n.bNetworkConnectable.as_bool(),
                });
            }
        }
        if rows.is_empty() {
            if let Some(e) = primeiro_erro {
                return Err(e);
            }
        }
        rows.sort_by_key(|n| (!n.connected, std::cmp::Reverse(n.signal)));
        Ok(rows)
    }
}
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
fn xml(network: &Network, password: &str) -> Result<(String, String), String> {
    if !network.connectable || !network.montavel() {
        return Err(
            "Esta rede exige um perfil de autenticação configurado pelo administrador.".into(),
        );
    }
    let protected = network.auth != DOT11_AUTH_ALGO_80211_OPEN.0;
    if protected
        && (!(8..=63).contains(&password.len())
            || !password.bytes().all(|b| (32..=126).contains(&b)))
    {
        return Err("A senha deve ter de 8 a 63 caracteres ASCII.".into());
    }
    let hex = network
        .ssid
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<String>();
    let name = format!("{PREFIXO_DO_PERFIL}{hex}");
    let auth = if !protected {
        "open"
    } else if network.auth == DOT11_AUTH_ALGO_WPA3_SAE.0 {
        "WPA3SAE"
    } else {
        "WPA2PSK"
    };
    let cipher = if protected { "AES" } else { "none" };
    let key = zeroize::Zeroizing::new(if protected {
        format!("<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>",escape(password))
    } else {
        String::new()
    });
    Ok((name.clone(),format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{name}</name><SSIDConfig><SSID><hex>{hex}</hex></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode><MSM><security><authEncryption><authentication>{auth}</authentication><encryption>{cipher}</encryption><useOneX>false</useOneX></authEncryption>{}</security></MSM></WLANProfile>",key.as_str())))
}
pub fn connect(network: &Network, password: &str) -> Result<String, String> {
    unsafe {
        let client = Client::new()?;
        // Perfil nosso com senha nova: refeito por cima (a senha velha estava errada).
        let refazer = network.perfil_nosso() && !password.is_empty();
        let profile = if network.profile.is_empty() || refazer {
            let (name, xml) = xml(network, password)?;
            let xml = zeroize::Zeroizing::new(xml);
            let encoded = zeroize::Zeroizing::new(wide(&xml));
            let mut reason = 0;
            /* POR CIMA: o nome é só nosso ("Vitrine-<ssid>"), e um perfil que sobrou de uma
             * tentativa (outra placa, rede que sumiu e voltou) recusava o novo com o erro
             * 183 em vez de ser trocado. */
            check(WlanSetProfile(
                client.0,
                &network.interface,
                WLAN_PROFILE_USER,
                PCWSTR(encoded.as_ptr()),
                PCWSTR::null(),
                true,
                None,
                &mut reason,
            ))?;
            name
        } else {
            network.profile.clone()
        };
        let encoded = wide(&profile);
        let request = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: PCWSTR(encoded.as_ptr()),
            dot11BssType: dot11_BSS_type_infrastructure,
            ..Default::default()
        };
        check(WlanConnect(client.0, &network.interface, &request, None))?;
        Ok("Conexão solicitada ao Windows. Atualize para conferir o estado.".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_encodes_raw_ssid_and_escapes_password() {
        let n = Network {
            interface: GUID::zeroed(),
            ssid: vec![0, 255, 60],
            name: "not XML".into(),
            profile: String::new(),
            signal: 90,
            connected: false,
            auth: 7,
            cipher: 4,
            connectable: true,
        };
        let (_, xml) = xml(&n, "pass&<word").unwrap();
        assert!(xml.contains("<hex>00FF3C</hex>"));
        assert!(xml.contains("pass&amp;&lt;word"));
        assert!(!xml.contains("<name>not XML"));
        assert!(super::xml(&n, "short").is_err());
    }

    /// Senha errada gravava o perfil e a rede nunca mais pedia senha: o perfil do
    /// Tungsten fora do ar pede de novo; o do Windows e o conectado não.
    #[test]
    fn senha_errada_no_perfil_nosso_pode_ser_trocada() {
        let rede = |profile: &str, connected: bool| Network {
            interface: GUID::zeroed(),
            ssid: b"Casa".to_vec(),
            name: "Casa".into(),
            profile: profile.into(),
            signal: 80,
            connected,
            auth: DOT11_AUTH_ALGO_RSNA_PSK.0,
            cipher: DOT11_CIPHER_ALGO_CCMP.0,
            connectable: true,
        };
        assert!(rede("", false).needs_password());
        assert!(rede("Vitrine-43617361", false).needs_password());
        assert!(!rede("Vitrine-43617361", true).needs_password());
        assert!(!rede("Casa", false).needs_password(), "perfil do Windows: a senha é dele");
        let (nome, _) = xml(&rede("Vitrine-43617361", false), "senha-nova-123").unwrap();
        assert_eq!(nome, "Vitrine-43617361", "refeito com o mesmo nome, por cima");
        let mut aberta = rede("Vitrine-43617361", false);
        aberta.auth = DOT11_AUTH_ALGO_80211_OPEN.0;
        assert!(!aberta.needs_password());
        let mut empresa = rede("Empresa", false);
        empresa.auth = DOT11_AUTH_ALGO_RSNA.0;
        assert!(empresa.supported(), "perfil do administrador conecta");
        assert!(xml(&empresa, "qualquer-senha").is_err(), "e não é refeito");
    }
}

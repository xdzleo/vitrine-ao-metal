//! Public session health only. Credentials never cross into the renderer.
//! Memory-scan login receives no XSTS NotAfter; a validation time is NOT expiry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Health { #[default] Disconnected, Validated, Rejected, Unavailable }

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub health: Health,
    pub checking: bool,
    pub validated_at: String,
}

impl Status {
    pub fn label(&self) -> &'static str {
        if self.checking { return "Verificando sessão…"; }
        match self.health {
            Health::Disconnected => "Conta não conectada",
            Health::Validated => "Sessão validada pelo Xbox",
            Health::Rejected => "Sessão recusada · conecte novamente",
            Health::Unavailable => "Não foi possível verificar agora",
        }
    }
    pub fn needs_login(&self) -> bool {
        matches!(self.health, Health::Disconnected | Health::Rejected)
    }
    pub fn complete(&mut self, result: Health, local_time: String) {
        self.checking = false;
        self.health = result;
        // Network failures do not become "expired", or erase the last valid check.
        if result == Health::Validated { self.validated_at = local_time; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_expiry_is_never_inferred_from_a_valid_check() {
        let mut status = Status::default();
        assert!(status.needs_login());
        status.complete(Health::Validated, "08/09/2026 às 12:30".into());
        assert!(!status.needs_login());
        assert_eq!(status.validated_at, "08/09/2026 às 12:30");
        status.checking = true;
        status.complete(Health::Unavailable, "ignored".into());
        assert!(!status.checking);
        assert!(!status.needs_login(), "network failure is not an expired token");
        assert_eq!(status.validated_at, "08/09/2026 às 12:30");
    }
    #[test]
    fn rejection_requires_login_until_a_new_validation() {
        let mut status = Status::default();
        status.complete(Health::Rejected, String::new());
        assert!(status.needs_login());
        status.complete(Health::Validated, "09/09/2026 às 08:00".into());
        assert!(!status.needs_login());
    }
}

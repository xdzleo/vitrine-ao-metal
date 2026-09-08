#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Family {
    #[default]
    Xbox,
    PlayStation,
}

impl Family {
    pub fn from_usb(vendor: u16) -> Self {
        if vendor == 0x054c {
            Self::PlayStation
        } else {
            Self::Xbox
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preference {
    #[default]
    Auto,
    Xbox,
    PlayStation,
}

impl Preference {
    pub fn parse(value: &str) -> Self {
        match value {
            "xbox" => Self::Xbox,
            "playstation" => Self::PlayStation,
            _ => Self::Auto,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Xbox => "xbox",
            Self::PlayStation => "playstation",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automático",
            Self::Xbox => "Xbox",
            Self::PlayStation => "PlayStation",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Xbox,
            Self::Xbox => Self::PlayStation,
            Self::PlayStation => Self::Auto,
        }
    }
    pub fn resolve(self, connected: Family) -> Family {
        match self {
            Self::Auto => connected,
            Self::Xbox => Family::Xbox,
            Self::PlayStation => Family::PlayStation,
        }
    }
}

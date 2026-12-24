//! O pouco de Protocol Buffers que os amigos da Steam e da Ubisoft usam: escrever e ler campos
//! pelo número, sem gerar código. O que chega vem da rede: um tamanho torto acaba a leitura.

#[derive(Default)]
pub struct Escreve(pub Vec<u8>);

impl Escreve {
    pub fn new() -> Self { Self::default() }
    fn bruto(&mut self, mut n: u64) {
        while n >= 0x80 {
            self.0.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.0.push(n as u8);
    }
    pub fn num(mut self, campo: u32, n: u64) -> Self {
        self.bruto((campo as u64) << 3);
        self.bruto(n);
        self
    }
    pub fn f64(mut self, campo: u32, n: u64) -> Self {
        self.bruto((campo as u64) << 3 | 1);
        self.0.extend(n.to_le_bytes());
        self
    }
    pub fn f32(mut self, campo: u32, n: u32) -> Self {
        self.bruto((campo as u64) << 3 | 5);
        self.0.extend(n.to_le_bytes());
        self
    }
    pub fn bytes(mut self, campo: u32, b: impl AsRef<[u8]>) -> Self {
        let b = b.as_ref();
        self.bruto((campo as u64) << 3 | 2);
        self.bruto(b.len() as u64);
        self.0.extend_from_slice(b);
        self
    }
    /// Uma mensagem dentro da outra.
    pub fn msg(self, campo: u32, m: Escreve) -> Self { self.bytes(campo, m.0) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Valor<'a> { Num(u64), Bytes(&'a [u8]) }

impl<'a> Valor<'a> {
    pub fn num(self) -> u64 { match self { Valor::Num(n) => n, Valor::Bytes(_) => 0 } }
    pub fn sim(self) -> bool { self.num() != 0 }
    pub fn bytes(self) -> &'a [u8] { match self { Valor::Bytes(b) => b, Valor::Num(_) => &[] } }
    pub fn texto(self) -> String { String::from_utf8_lossy(self.bytes()).into_owned() }
}

/// Os campos de uma mensagem, na ordem em que vieram.
pub struct Le<'a>(pub &'a [u8]);

impl<'a> Le<'a> {
    fn bruto(&mut self) -> Option<u64> {
        let mut n = 0u64;
        for i in 0..10 {
            let (&b, resto) = self.0.split_first()?;
            self.0 = resto;
            n |= ((b & 0x7f) as u64).checked_shl(i * 7).unwrap_or(0);
            if b < 0x80 { return Some(n); }
        }
        None
    }
    fn corta(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.0.len() { return None; }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
}

impl<'a> Iterator for Le<'a> {
    type Item = (u32, Valor<'a>);
    fn next(&mut self) -> Option<Self::Item> {
        if self.0.is_empty() { return None; }
        let r = (|| {
            let t = self.bruto()?;
            let campo = u32::try_from(t >> 3).ok().filter(|c| *c != 0)?;
            Some((campo, match t & 7 {
                0 => Valor::Num(self.bruto()?),
                1 => Valor::Num(u64::from_le_bytes(self.corta(8)?.try_into().ok()?)),
                5 => Valor::Num(u32::from_le_bytes(self.corta(4)?.try_into().ok()?) as u64),
                2 => { let n = usize::try_from(self.bruto()?).ok()?; Valor::Bytes(self.corta(n)?) }
                _ => return None,
            }))
        })();
        if r.is_none() { self.0 = &[]; }
        r
    }
}

/// O último valor de um campo.
pub fn campo(b: &[u8], n: u32) -> Option<Valor<'_>> { Le(b).filter(|(c, _)| *c == n).last().map(|(_, v)| v) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vai_e_volta() {
        let e = Escreve::new().num(1, 300).f64(22, u64::MAX).f32(5, 7).bytes(108, "olá").msg(3, Escreve::new().num(2, 1));
        let v: Vec<_> = Le(&e.0).collect();
        assert_eq!(v[0], (1, Valor::Num(300)));
        assert_eq!(v[1], (22, Valor::Num(u64::MAX)));
        assert_eq!(v[2], (5, Valor::Num(7)));
        assert_eq!(v[3].1.texto(), "olá");
        assert!(campo(v[4].1.bytes(), 2).unwrap().sim());
    }
    #[test]
    fn torto_acaba_sem_cair() {
        for b in [&[0xffu8; 20][..], &[0x0a, 0xff, 0xff, 0xff, 0xff, 0x0f, 1], &[0x09, 1, 2], &[0x00], &[0x0b]] { assert_eq!(Le(b).count(), 0); }
        assert_eq!(Le(&[0x08, 1, 0x0a, 9]).count(), 1);
    }
}

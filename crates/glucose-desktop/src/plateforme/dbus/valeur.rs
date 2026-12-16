//! **Les valeurs de D-Bus et leur forme sur le fil** (spécification D-Bus, « Type System » et
//! « Marshaling (Wire Format) »). Chaque valeur s'aligne sur sa taille — 4 pour un entier de 32
//! bits, une chaîne ou la longueur d'un tableau, 8 pour un entier de 64 bits, une structure ou une
//! entrée de dictionnaire —, les octets de remplissage sont nuls, et l'alignement se compte depuis
//! le début du message.

/// Une valeur de D-Bus. Un tableau garde la signature de ses éléments : vide, il la dit encore.
#[derive(Clone, Debug, PartialEq)]
pub enum Valeur {
    Octet(u8),
    Booleen(bool),
    I16(i16),
    U16(u16),
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    Double(f64),
    Texte(String),
    Chemin(String),
    Signature(String),
    Variante(Box<Valeur>),
    Tableau(String, Vec<Valeur>),
    Struct(Vec<Valeur>),
    Entree(Box<Valeur>, Box<Valeur>),
}

/// La profondeur d'imbrication que la spécification permet : 32 tableaux et 32 structures.
const PROFONDEUR_MAX: usize = 64;

impl Valeur {
    /// Sa signature : `u`, `as`, `a{sv}`, `(ub)`…
    pub fn signature(&self) -> String {
        match self {
            Self::Variante(_) => "v".into(),
            Self::Tableau(element, _) => format!("a{element}"),
            Self::Struct(champs) => format!("({})", signature_de(champs)),
            Self::Entree(cle, valeur) => format!("{{{}{}}}", cle.signature(), valeur.signature()),
            simple => char::from(simple.code()).to_string(),
        }
    }

    fn code(&self) -> u8 {
        match self {
            Self::Octet(_) => b'y',
            Self::Booleen(_) => b'b',
            Self::I16(_) => b'n',
            Self::U16(_) => b'q',
            Self::I32(_) => b'i',
            Self::U32(_) => b'u',
            Self::I64(_) => b'x',
            Self::U64(_) => b't',
            Self::Double(_) => b'd',
            Self::Texte(_) => b's',
            Self::Chemin(_) => b'o',
            Self::Signature(_) => b'g',
            Self::Variante(_) => b'v',
            Self::Tableau(..) => b'a',
            Self::Struct(_) => b'(',
            Self::Entree(..) => b'{',
        }
    }

    /// Ce qu'une variante contient, à travers toutes ses enveloppes.
    pub fn deballee(&self) -> &Valeur {
        match self {
            Self::Variante(v) => v.deballee(),
            v => v,
        }
    }
}

/// La signature d'une suite de valeurs, comme le champ SIGNATURE d'un message.
pub fn signature_de(valeurs: &[Valeur]) -> String {
    valeurs.iter().map(Valeur::signature).collect()
}

/// L'alignement d'un type, par la première lettre de sa signature.
fn alignement(code: u8) -> usize {
    match code {
        b'n' | b'q' => 2,
        b'b' | b'i' | b'u' | b's' | b'o' | b'a' | b'h' => 4,
        b'x' | b't' | b'd' | b'(' | b'{' => 8,
        _ => 1,
    }
}

/// **Écrit des valeurs**, alignées depuis le début du message.
#[derive(Default)]
pub struct Ecrivain {
    pub octets: Vec<u8>,
}

impl Ecrivain {
    pub fn aligner(&mut self, n: usize) {
        while !self.octets.len().is_multiple_of(n) {
            self.octets.push(0);
        }
    }

    fn u32(&mut self, v: u32) {
        self.aligner(4);
        self.octets.extend_from_slice(&v.to_le_bytes());
    }

    fn texte(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.octets.extend_from_slice(s.as_bytes());
        self.octets.push(0);
    }

    pub fn signature(&mut self, s: &str) {
        self.octets.push(s.len() as u8);
        self.octets.extend_from_slice(s.as_bytes());
        self.octets.push(0);
    }

    pub fn valeur(&mut self, v: &Valeur) {
        self.aligner(alignement(v.code()));
        match v {
            Valeur::Octet(o) => self.octets.push(*o),
            Valeur::Booleen(b) => self.u32(u32::from(*b)),
            Valeur::I16(n) => self.octets.extend_from_slice(&n.to_le_bytes()),
            Valeur::U16(n) => self.octets.extend_from_slice(&n.to_le_bytes()),
            Valeur::I32(n) => self.octets.extend_from_slice(&n.to_le_bytes()),
            Valeur::U32(n) => self.u32(*n),
            Valeur::I64(n) => self.octets.extend_from_slice(&n.to_le_bytes()),
            Valeur::U64(n) => self.octets.extend_from_slice(&n.to_le_bytes()),
            Valeur::Double(n) => self.octets.extend_from_slice(&n.to_le_bytes()),
            Valeur::Texte(s) | Valeur::Chemin(s) => self.texte(s),
            Valeur::Signature(s) => self.signature(s),
            Valeur::Variante(dedans) => {
                self.signature(&dedans.signature());
                self.valeur(dedans);
            }
            Valeur::Tableau(element, elements) => {
                let longueur = self.octets.len();
                self.u32(0);
                self.aligner(alignement(
                    element.as_bytes().first().copied().unwrap_or(b'y'),
                ));
                let debut = self.octets.len();
                elements.iter().for_each(|e| self.valeur(e));
                let n = (self.octets.len() - debut) as u32;
                self.octets[longueur..longueur + 4].copy_from_slice(&n.to_le_bytes());
            }
            Valeur::Struct(champs) => champs.iter().for_each(|c| self.valeur(c)),
            Valeur::Entree(cle, valeur) => {
                self.valeur(cle);
                self.valeur(valeur);
            }
        }
    }
}

/// **Lit des valeurs** dans un message entier : `gros` dit un message gros-boutiste (`B`).
pub struct Lecteur<'a> {
    pub octets: &'a [u8],
    pub pos: usize,
    pub gros: bool,
}

impl Lecteur<'_> {
    pub fn aligner(&mut self, n: usize) -> Result<(), String> {
        let fin = self.pos.next_multiple_of(n);
        let bourre = self.octets.get(self.pos..fin).ok_or("message tronqué")?;
        if bourre.iter().any(|o| *o != 0) {
            return Err("un remplissage non nul".into());
        }
        self.pos = fin;
        Ok(())
    }

    fn prendre<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let o = self
            .octets
            .get(self.pos..self.pos + N)
            .ok_or("message tronqué")?;
        self.pos += N;
        let mut t: [u8; N] = o.try_into().map_err(|_| "message tronqué")?;
        if self.gros {
            t.reverse();
        }
        Ok(t)
    }

    pub fn u32(&mut self) -> Result<u32, String> {
        self.aligner(4)?;
        Ok(u32::from_le_bytes(self.prendre()?))
    }

    fn octets_puis_nul(&mut self, n: usize) -> Result<String, String> {
        let o = self
            .octets
            .get(self.pos..self.pos + n + 1)
            .ok_or("message tronqué")?;
        if o[n] != 0 {
            return Err("une chaîne sans son zéro final".into());
        }
        self.pos += n + 1;
        String::from_utf8(o[..n].to_vec()).map_err(|_| "une chaîne qui n'est pas de l'UTF-8".into())
    }

    pub fn signature(&mut self) -> Result<String, String> {
        let [n] = self.prendre::<1>()?;
        self.octets_puis_nul(usize::from(n))
    }

    /// Les valeurs d'une signature entière (le corps d'un message).
    pub fn valeurs(&mut self, signature: &str) -> Result<Vec<Valeur>, String> {
        let s = signature.as_bytes();
        let mut i = 0;
        let mut valeurs = Vec::new();
        while i < s.len() {
            valeurs.push(self.valeur(s, &mut i, 0)?);
        }
        Ok(valeurs)
    }

    /// La valeur du type complet qui commence à `s[*i]` ; avance `*i` après lui.
    fn valeur(&mut self, s: &[u8], i: &mut usize, profondeur: usize) -> Result<Valeur, String> {
        if profondeur > PROFONDEUR_MAX {
            return Err("des valeurs imbriquées trop profond".into());
        }
        let code = *s.get(*i).ok_or("une signature incomplète")?;
        *i += 1;
        self.aligner(alignement(code))?;
        Ok(match code {
            b'y' => Valeur::Octet(self.prendre::<1>()?[0]),
            b'b' => match self.u32()? {
                0 => Valeur::Booleen(false),
                1 => Valeur::Booleen(true),
                _ => return Err("un booléen ni 0 ni 1".into()),
            },
            b'n' => Valeur::I16(i16::from_le_bytes(self.prendre()?)),
            b'q' => Valeur::U16(u16::from_le_bytes(self.prendre()?)),
            b'i' => Valeur::I32(i32::from_le_bytes(self.prendre()?)),
            b'u' => Valeur::U32(self.u32()?),
            b'x' => Valeur::I64(i64::from_le_bytes(self.prendre()?)),
            b't' => Valeur::U64(u64::from_le_bytes(self.prendre()?)),
            b'd' => Valeur::Double(f64::from_le_bytes(self.prendre()?)),
            b's' | b'o' => {
                let n = self.u32()? as usize;
                let texte = self.octets_puis_nul(n)?;
                if code == b's' {
                    Valeur::Texte(texte)
                } else {
                    Valeur::Chemin(texte)
                }
            }
            b'g' => Valeur::Signature(self.signature()?),
            b'v' => {
                let dedans = self.signature()?;
                let mut j = 0;
                let v = self.valeur(dedans.as_bytes(), &mut j, profondeur + 1)?;
                if j != dedans.len() {
                    return Err("une variante de plus d'un type".into());
                }
                Valeur::Variante(Box::new(v))
            }
            b'a' => self.tableau(s, i, profondeur)?,
            b'(' => {
                let mut champs = Vec::new();
                while s.get(*i) != Some(&b')') {
                    champs.push(self.valeur(s, i, profondeur + 1)?);
                }
                *i += 1;
                if champs.is_empty() {
                    // La spécification les interdit ; et une structure vide ne prend aucun
                    // octet : un tableau d'elles ne finirait jamais (trouvé par le fuzz).
                    return Err("une structure vide".into());
                }
                Valeur::Struct(champs)
            }
            b'{' => {
                let cle = self.valeur(s, i, profondeur + 1)?;
                let valeur = self.valeur(s, i, profondeur + 1)?;
                if s.get(*i) != Some(&b'}') {
                    return Err("une entrée de dictionnaire mal fermée".into());
                }
                *i += 1;
                Valeur::Entree(Box::new(cle), Box::new(valeur))
            }
            autre => return Err(format!("un type inconnu ({})", char::from(autre))),
        })
    }

    /// Un tableau : sa longueur en octets, puis ses éléments jusqu'à elle.
    fn tableau(&mut self, s: &[u8], i: &mut usize, profondeur: usize) -> Result<Valeur, String> {
        let n = self.u32()? as usize;
        let element = *s.get(*i).ok_or("un tableau sans type")?;
        self.aligner(alignement(element))?;
        let fin = self.pos.checked_add(n).filter(|f| *f <= self.octets.len());
        let fin = fin.ok_or("un tableau plus long que son message")?;
        let debut_sig = *i;
        let mut elements = Vec::new();
        // Vide, sa signature se saute quand même jusqu'au bout du type de ses éléments.
        *i = fin_du_type(s, debut_sig)?;
        while self.pos < fin {
            *i = debut_sig;
            elements.push(self.valeur(s, i, profondeur + 1)?);
        }
        if self.pos != fin {
            return Err("un tableau qui déborde de sa longueur".into());
        }
        let signature = String::from_utf8_lossy(&s[debut_sig..*i]).into_owned();
        Ok(Valeur::Tableau(signature, elements))
    }
}

/// L'indice juste après le type complet qui commence à `s[i]`.
fn fin_du_type(s: &[u8], i: usize) -> Result<usize, String> {
    let mut profondeur = 0usize;
    let mut j = i;
    loop {
        let c = *s.get(j).ok_or("une signature incomplète")?;
        j += 1;
        match c {
            b'a' => continue,
            b'(' | b'{' => profondeur += 1,
            b')' | b'}' => {
                profondeur = profondeur
                    .checked_sub(1)
                    .ok_or("une signature mal fermée")?
            }
            _ => {}
        }
        if profondeur == 0 {
            return Ok(j);
        }
    }
}

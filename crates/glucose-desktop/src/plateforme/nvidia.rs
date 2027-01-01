//! **Le profil NVIDIA de Glucose** (fiche 267) : sur un PC Windows à carte NVIDIA, l'application
//! NVIDIA prend Glucose pour un jeu et lui pose « Éclat dynamique RTX » (RTX Dynamic Vibrance) et
//! RTX HDR : toute l'interface sort sursaturée. Une capture d'écran ne le montre pas — le filtre
//! agit à la sortie vers l'écran.
//!
//! Ce module crée, **une fois**, un profil « Glucose » dans le pilote (NvAPI, la bibliothèque
//! `nvapi64.dll` que le pilote installe) avec ces deux réglages à zéro, et rien d'autre. Il ne
//! touche à rien si l'exécutable a déjà un profil (un réglage à lui prime), reste silencieux
//! quand la bibliothèque manque (pas de NVIDIA), et se défait par `DeleteProfile`.
//!
//! # Ce qui est vérifié, et ce qui ne l'est pas
//!
//! Les appels (identifiants de `nvapi_QueryInterface`) et les structures viennent des en-têtes
//! publiés par NVIDIA (`NVIDIA/nvapi`, `nvapi_interface.h` et `nvapi.h`) ; leurs tailles sont
//! gardées par des épreuves. Les identifiants des deux réglages viennent de NVIDIA Profile
//! Inspector (`CustomSettingNames.xml`) : NVIDIA ne les documente pas. **L'effet réel ne
//! s'essaie que sur un PC Windows à carte NVIDIA** : la logique de décision ([`regler`]) s'éprouve
//! ici, l'écran de l'utilisateur tranche le reste.

/// Le nom du profil créé dans le pilote.
pub const PROFIL: &str = "Glucose";

/// Les réglages mis à zéro : `(identifiant, nom)`. Source : NVIDIA Profile Inspector.
pub const REGLAGES: [(u32, &str); 2] = [
    (0x0098_0880, "RTX Dynamic Vibrance - Enable"),
    (0x00DD_48FB, "RTX HDR - Enable"),
];

/// `NvAPI_UnicodeString` : `NvU16[NVAPI_UNICODE_STRING_MAX]`, 2048 unités.
#[cfg(any(windows, test))]
type Chaine = [u16; 2048];

#[cfg(any(windows, test))]
/// `NVDRS_PROFILE_V1`.
#[repr(C)]
struct Profil {
    version: u32,
    nom: Chaine,
    gpu: u32,
    predefini: u32,
    applications: u32,
    reglages: u32,
}

#[cfg(any(windows, test))]
/// `NVDRS_APPLICATION_V4`.
#[repr(C)]
struct Application {
    version: u32,
    predefinie: u32,
    nom: Chaine,
    convivial: Chaine,
    lanceur: Chaine,
    fichier: Chaine,
    drapeaux: u32,
    ligne: Chaine,
}

#[cfg(any(windows, test))]
/// `NVDRS_SETTING_V1`, sous `pack(4)` : deux unions de 4 100 octets (`NVDRS_BINARY_SETTING`,
/// la plus grande), dont on n'écrit que le premier `u32` (`u32CurrentValue`).
#[repr(C, packed(4))]
struct Reglage {
    version: u32,
    nom: Chaine,
    id: u32,
    genre: u32,
    lieu: u32,
    predefini_courant: u32,
    predefini_valide: u32,
    predefinie: [u32; 1025],
    courante: [u32; 1025],
}

#[cfg(any(windows, test))]
/// `MAKE_NVAPI_VERSION(T, n)` : la taille de `T`, puis `n` au-dessus de seize bits.
fn version<T>(n: u32) -> u32 {
    u32::try_from(std::mem::size_of::<T>()).unwrap_or(0) | (n << 16)
}

#[cfg(any(windows, test))]
/// Une chaîne pour NvAPI : UTF-16, terminée par zéro, tronquée sans couper la terminaison.
fn chaine(texte: &str) -> Chaine {
    let mut sortie = [0u16; 2048];
    for (case, unite) in sortie.iter_mut().take(2047).zip(texte.encode_utf16()) {
        *case = unite;
    }
    sortie
}

#[cfg(any(windows, test))]
fn profil(nom: &str) -> Profil {
    Profil {
        version: version::<Profil>(1),
        nom: chaine(nom),
        gpu: 0,
        predefini: 0,
        applications: 0,
        reglages: 0,
    }
}

#[cfg(any(windows, test))]
fn application(exe: &str) -> Application {
    Application {
        version: version::<Application>(4),
        predefinie: 0,
        nom: chaine(exe),
        convivial: chaine(""),
        lanceur: chaine(""),
        fichier: chaine(""),
        drapeaux: 0,
        ligne: chaine(""),
    }
}

#[cfg(any(windows, test))]
/// Un réglage de type `NVDRS_DWORD_TYPE` (0), au profil courant (0), à cette valeur.
fn reglage(id: u32, valeur: u32) -> Reglage {
    let mut r = Reglage {
        version: version::<Reglage>(1),
        nom: chaine(""),
        id,
        genre: 0,
        lieu: 0,
        predefini_courant: 0,
        predefini_valide: 0,
        predefinie: [0; 1025],
        courante: [0; 1025],
    };
    r.courante[0] = valeur;
    r
}

/// Ce que [`regler`] demande au pilote : un fil de NvAPI, ou un double d'épreuve.
pub trait Pilote {
    /// L'exécutable a-t-il déjà un profil, quel qu'il soit ?
    fn application_connue(&mut self, exe: &str) -> bool;
    /// Retient le profil de ce nom s'il existe.
    fn trouver_le_profil(&mut self, nom: &str) -> bool;
    /// Crée le profil de ce nom et le retient.
    fn creer_le_profil(&mut self, nom: &str) -> bool;
    /// Rattache l'exécutable au profil retenu.
    fn rattacher(&mut self, exe: &str) -> bool;
    /// Pose un réglage sur le profil retenu.
    fn poser(&mut self, id: u32, valeur: u32) -> bool;
    /// Écrit les changements dans le pilote.
    fn enregistrer(&mut self) -> bool;
}

/// Ce qu'a donné [`regler`].
#[derive(Debug, PartialEq, Eq)]
pub enum Issue {
    /// L'exécutable avait déjà un profil : rien touché.
    DejaPris,
    /// Le profil est créé et enregistré.
    Cree,
    /// Un appel a refusé ; rien d'enregistré après lui.
    Echec(&'static str),
}

/// **La décision** : créer le profil de Glucose, une seule fois, et ne jamais écraser celui qui
/// existe.
pub fn regler(pilote: &mut impl Pilote, exe: &str) -> Issue {
    if pilote.application_connue(exe) {
        return Issue::DejaPris;
    }
    if !pilote.trouver_le_profil(PROFIL) && !pilote.creer_le_profil(PROFIL) {
        return Issue::Echec("créer le profil");
    }
    if !pilote.rattacher(exe) {
        return Issue::Echec("rattacher l'exécutable");
    }
    for (id, _) in REGLAGES {
        if !pilote.poser(id, 0) {
            return Issue::Echec("poser un réglage");
        }
    }
    if pilote.enregistrer() {
        Issue::Cree
    } else {
        Issue::Echec("enregistrer")
    }
}

/// **Au démarrage**, sous Windows : sur un fil à part (le pilote charge toute sa base), régler
/// le profil de cet exécutable. Ailleurs, rien.
pub fn au_demarrage() {
    #[cfg(windows)]
    {
        let Some(exe) = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        else {
            return;
        };
        let _ = std::thread::Builder::new()
            .name("profil-nvidia".into())
            .spawn(move || {
                // Pas de NVIDIA : pas de bibliothèque, et pas un mot.
                let Some(mut reel) = reel::Nvapi::ouvrir() else {
                    return;
                };
                match regler(&mut reel, &exe) {
                    Issue::Cree => {
                        crate::dire_erreur!("[Glucose] profil NVIDIA « {PROFIL} » créé pour {exe}")
                    }
                    Issue::DejaPris => {}
                    Issue::Echec(quoi) => {
                        crate::dire_erreur!("[Glucose] profil NVIDIA : échec ({quoi})")
                    }
                }
            });
    }
}

#[cfg(windows)]
mod reel {
    use super::{application, profil, reglage, Application, Chaine, Pilote, Profil, Reglage};
    use std::ffi::c_void;
    use windows::core::{s, w};
    use windows::Win32::System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };

    type Statut = i32;
    type Interroger = unsafe extern "C" fn(u32) -> *mut c_void;
    type Initialiser = unsafe extern "C" fn() -> Statut;
    type OuvrirSession = unsafe extern "C" fn(*mut *mut c_void) -> Statut;
    type DeSession = unsafe extern "C" fn(*mut c_void) -> Statut;
    type TrouverProfil = unsafe extern "C" fn(*mut c_void, *const u16, *mut *mut c_void) -> Statut;
    type CreerProfil = unsafe extern "C" fn(*mut c_void, *mut Profil, *mut *mut c_void) -> Statut;
    type CreerApplication =
        unsafe extern "C" fn(*mut c_void, *mut c_void, *mut Application) -> Statut;
    type TrouverApplication =
        unsafe extern "C" fn(*mut c_void, *const u16, *mut *mut c_void, *mut Application) -> Statut;
    type Poser = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut Reglage) -> Statut;

    /// Les appels de NvAPI et la session ouverte. `Drop` ferme la session.
    pub struct Nvapi {
        session: *mut c_void,
        profil: *mut c_void,
        fermer: DeSession,
        charger: DeSession,
        enregistrer: DeSession,
        trouver_profil: TrouverProfil,
        creer_profil: CreerProfil,
        creer_application: CreerApplication,
        trouver_application: TrouverApplication,
        poser: Poser,
    }

    /// L'appel d'identifiant `id`, ou rien si le pilote ne le connaît pas.
    ///
    /// # Safety
    /// `T` doit être le type de pointeur de fonction que NvAPI donne à cet identifiant.
    unsafe fn appel<T: Copy>(interroger: Interroger, id: u32) -> Option<T> {
        debug_assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<*mut c_void>());
        // SAFETY: `interroger` vient de la bibliothèque, jamais déchargée ; un identifiant inconnu rend un
        // pointeur nul, traité juste après.
        let p = unsafe { interroger(id) };
        if p.is_null() {
            None
        } else {
            // SAFETY: `p` n'est pas nul, et l'appelant garantit que `T` est le type de cette fonction, donc
            // de la taille d'un pointeur.
            Some(unsafe { std::mem::transmute_copy::<*mut c_void, T>(&p) })
        }
    }

    impl Nvapi {
        /// Charge `nvapi64.dll`, ouvre une session et charge les profils ; `None` à la première
        /// absence (pas de NVIDIA, ou un pilote qui ne connaît pas un appel).
        pub fn ouvrir() -> Option<Self> {
            // Identifiants : `NVIDIA/nvapi`, `nvapi_interface.h`.
            // SAFETY: la bibliothèque n'est jamais déchargée, ses fonctions restent donc valables ; chaque
            // type ci-dessus est la signature que cet en-tête donne à son identifiant. `me.session` vit
            // pendant qu'`ouvrir` l'écrit, et ne sert qu'une fois ouverte.
            unsafe {
                let dll =
                    LoadLibraryExW(w!("nvapi64.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
                let q = GetProcAddress(dll, s!("nvapi_QueryInterface"))?;
                let interroger: Interroger = std::mem::transmute(q);
                let initialiser = appel::<Initialiser>(interroger, 0x0150_E828)?;
                let ouvrir = appel::<OuvrirSession>(interroger, 0x0694_D52E)?;
                let mut me = Nvapi {
                    session: std::ptr::null_mut(),
                    profil: std::ptr::null_mut(),
                    fermer: appel(interroger, 0xDAD9_CFF8)?,
                    charger: appel(interroger, 0x375D_BD6B)?,
                    enregistrer: appel(interroger, 0xFCBC_7E14)?,
                    trouver_profil: appel(interroger, 0x7E4A_9A0B)?,
                    creer_profil: appel(interroger, 0xCC17_6068)?,
                    creer_application: appel(interroger, 0x4347_A9DE)?,
                    trouver_application: appel(interroger, 0xEEE5_66B2)?,
                    poser: appel(interroger, 0x577D_D202)?,
                };
                if initialiser() != 0 || ouvrir(&mut me.session) != 0 || me.session.is_null() {
                    return None;
                }
                // `Drop` ferme la session, même si le chargement échoue.
                if (me.charger)(me.session) != 0 {
                    return None;
                }
                Some(me)
            }
        }
    }

    impl Drop for Nvapi {
        fn drop(&mut self) {
            if !self.session.is_null() {
                // SAFETY: la session est ouverte (elle n'est pas nulle), et fermée ici une seule fois.
                let _ = unsafe { (self.fermer)(self.session) };
            }
        }
    }

    impl Pilote for Nvapi {
        fn application_connue(&mut self, exe: &str) -> bool {
            let nom: Chaine = super::chaine(exe);
            let mut trouve: *mut c_void = std::ptr::null_mut();
            let mut app = application(exe);
            // SAFETY: la session est ouverte ; `nom` est une `Chaine` entière, finie par un zéro ; `app`
            // annonce sa version et sa taille ; tout est local et vit pendant l'appel.
            unsafe {
                (self.trouver_application)(self.session, nom.as_ptr(), &mut trouve, &mut app) == 0
            }
        }

        fn trouver_le_profil(&mut self, nom: &str) -> bool {
            let nom: Chaine = super::chaine(nom);
            let mut p: *mut c_void = std::ptr::null_mut();
            // SAFETY: la session est ouverte ; `nom`, fini par un zéro, et `p` vivent pendant l'appel.
            let ok = unsafe { (self.trouver_profil)(self.session, nom.as_ptr(), &mut p) } == 0;
            if ok {
                self.profil = p;
            }
            ok && !p.is_null()
        }

        fn creer_le_profil(&mut self, nom: &str) -> bool {
            let mut info = profil(nom);
            let mut p: *mut c_void = std::ptr::null_mut();
            // SAFETY: la session est ouverte ; `info` annonce sa version et sa taille, et vit avec `p`
            // pendant l'appel.
            let ok = unsafe { (self.creer_profil)(self.session, &mut info, &mut p) } == 0;
            if ok {
                self.profil = p;
            }
            ok && !p.is_null()
        }

        fn rattacher(&mut self, exe: &str) -> bool {
            let mut app = application(exe);
            // SAFETY: la session est ouverte, et `profil` vient d'elle (`regler` le retient avant) ; `app`
            // annonce sa version et sa taille, et vit pendant l'appel.
            unsafe { (self.creer_application)(self.session, self.profil, &mut app) == 0 }
        }

        fn poser(&mut self, id: u32, valeur: u32) -> bool {
            let mut r = reglage(id, valeur);
            // SAFETY: la même session et son profil ; `r` annonce sa version et sa taille, et vit pendant
            // l'appel.
            unsafe { (self.poser)(self.session, self.profil, &mut r) == 0 }
        }

        fn enregistrer(&mut self) -> bool {
            // SAFETY: la session est ouverte ; l'appel ne prend rien d'autre.
            unsafe { (self.enregistrer)(self.session) == 0 }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Les tailles des structures de NvAPI** (`nvapi.h`) : un décalage d'un octet ferait lire au
    /// pilote n'importe quoi. 4 + 2048 × 2 + 4 × 4 = 4 116 ; 4 × 3 + 2048 × 2 × 5 = 20 492 ;
    /// 4 + 4 096 + 4 × 5 + 2 × 4 100 = 12 320.
    #[test]
    fn test_les_structures_ont_la_taille_de_nvapi() {
        assert_eq!(std::mem::size_of::<Profil>(), 4116);
        assert_eq!(std::mem::size_of::<Application>(), 20492);
        assert_eq!(std::mem::size_of::<Reglage>(), 12320);
    }

    /// `MAKE_NVAPI_VERSION(T, n)` = taille | n << 16.
    #[test]
    fn test_les_versions_portent_la_taille_et_le_numero() {
        assert_eq!(version::<Profil>(1), 4116 | (1 << 16));
        assert_eq!(version::<Application>(4), 20492 | (4 << 16));
        assert_eq!(version::<Reglage>(1), 12320 | (1 << 16));
    }

    #[test]
    fn test_une_chaine_est_en_utf16_terminee_par_zero() {
        let c = chaine("Aé");
        assert_eq!(&c[..3], &[0x41, 0xE9, 0]);
        let longue = chaine(&"x".repeat(5000));
        assert_eq!(longue[2046], u16::from(b'x'));
        assert_eq!(longue[2047], 0, "la terminaison reste");
    }

    #[test]
    fn test_le_profil_et_l_application_portent_version_et_nom() {
        let p = profil("Glucose");
        assert_eq!(p.version, version::<Profil>(1));
        assert_eq!(&p.nom[..8], &chaine("Glucose")[..8]);
        assert_eq!((p.predefini, p.applications, p.reglages), (0, 0, 0));
        let a = application("g.exe");
        assert_eq!(a.version, version::<Application>(4));
        assert_eq!(&a.nom[..6], &chaine("g.exe")[..6]);
        assert_eq!((a.predefinie, a.drapeaux, a.ligne[0]), (0, 0, 0));
    }

    #[test]
    fn test_le_reglage_porte_son_identifiant_et_sa_valeur() {
        let r = reglage(0x0098_0880, 7);
        let (id, valeur, genre, lieu) = (r.id, r.courante[0], r.genre, r.lieu);
        assert_eq!((id, valeur, genre, lieu), (0x0098_0880, 7, 0, 0));
    }

    /// Un double de pilote qui note ce qu'on lui demande.
    #[derive(Default)]
    struct Faux {
        connue: bool,
        profil_existe: bool,
        refuse: Option<&'static str>,
        appels: Vec<String>,
    }

    impl Faux {
        fn essai(&mut self, nom: &'static str, trace: String) -> bool {
            self.appels.push(trace);
            self.refuse != Some(nom)
        }
    }

    impl Pilote for Faux {
        fn application_connue(&mut self, _: &str) -> bool {
            self.appels.push("connue".into());
            self.connue
        }
        fn trouver_le_profil(&mut self, _: &str) -> bool {
            self.appels.push("trouver".into());
            self.profil_existe
        }
        fn creer_le_profil(&mut self, _: &str) -> bool {
            self.essai("creer", "creer".into())
        }
        fn rattacher(&mut self, exe: &str) -> bool {
            self.essai("rattacher", format!("rattacher {exe}"))
        }
        fn poser(&mut self, id: u32, valeur: u32) -> bool {
            self.essai("poser", format!("poser {id:#x}={valeur}"))
        }
        fn enregistrer(&mut self) -> bool {
            self.essai("enregistrer", "enregistrer".into())
        }
    }

    #[test]
    fn test_un_executable_deja_pris_n_est_pas_touche() {
        let mut f = Faux {
            connue: true,
            ..Faux::default()
        };
        assert_eq!(regler(&mut f, "glucose-desktop.exe"), Issue::DejaPris);
        assert_eq!(f.appels, ["connue"], "rien d'écrit");
    }

    #[test]
    fn test_le_profil_est_cree_rattache_regle_puis_enregistre() {
        let mut f = Faux::default();
        assert_eq!(regler(&mut f, "g.exe"), Issue::Cree);
        assert_eq!(
            f.appels,
            [
                "connue",
                "trouver",
                "creer",
                "rattacher g.exe",
                "poser 0x980880=0",
                "poser 0xdd48fb=0",
                "enregistrer"
            ]
        );
    }

    #[test]
    fn test_un_profil_existant_sert_sans_etre_recree() {
        let mut f = Faux {
            profil_existe: true,
            ..Faux::default()
        };
        assert_eq!(regler(&mut f, "g.exe"), Issue::Cree);
        assert!(!f.appels.iter().any(|a| a == "creer"));
    }

    /// Chaque refus arrête la suite : rien n'est enregistré après un appel raté.
    #[test]
    fn test_un_refus_arrete_tout_et_rien_n_est_enregistre() {
        for (refus, texte) in [
            ("creer", "créer le profil"),
            ("rattacher", "rattacher l'exécutable"),
            ("poser", "poser un réglage"),
            ("enregistrer", "enregistrer"),
        ] {
            let mut f = Faux {
                refuse: Some(refus),
                ..Faux::default()
            };
            assert_eq!(regler(&mut f, "g.exe"), Issue::Echec(texte), "{refus}");
            if refus != "enregistrer" {
                assert!(!f.appels.iter().any(|a| a == "enregistrer"), "{refus}");
            }
        }
    }
}

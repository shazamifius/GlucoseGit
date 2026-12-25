//! **Le clavier virtuel** (CLAVIER-1) : `GameActivity` tient le texte qu'il réécrit, et
//! `MainActivity` dit chaque changement à Glucose, sur le fil de l'interface, avec son rang
//! (CLAVIER-2). Les positions restent en unités UTF-16, celles de Java : le miroir les convertit.

use crate::java::Activite;
use glucose_desktop::plateforme::clavier::{Clavier, Envoi, EtatDuClavier, Genre, Lu};
use jni::objects::{JClass, JString};
use jni::sys::{jint, jlong};
use jni::EnvUnowned;
use std::sync::{Mutex, PoisonError};
use winit::platform::android::activity::input::{ImeOptions, InputType, TextInputAction};

pub struct DuTelephone(pub Activite);

/// Ce que Java a dit en dernier : l'état et son rang, d'un seul tenant.
static LU: Mutex<Option<Lu>> = Mutex::new(None);

/// `MainActivity.recevoirLeClavier` : le clavier tient autre chose.
#[no_mangle]
pub extern "system" fn Java_com_glucose_app_MainActivity_recevoirLeClavier<'l>(
    mut env: EnvUnowned<'l>,
    _classe: JClass<'l>,
    texte: JString<'l>,
    ancre: jint,
    tete: jint,
    de: jint,
    a: jint,
    rang: jlong,
    sur: jlong,
) {
    let texte = env
        .with_env(|env| -> jni::errors::Result<Option<String>> {
            texte.try_to_string(env).map(Some)
        })
        .resolve::<jni::errors::LogErrorAndDefault>();
    // Un texte illisible ne se dit pas : Glucose garde ce qu'il savait.
    let Some(texte) = texte else {
        return;
    };
    let unite = |v: jint| usize::try_from(v).unwrap_or(0);
    let lu = Lu {
        etat: EtatDuClavier {
            texte,
            selection: (unite(ancre), unite(tete)),
            composition: (de >= 0 && a > de).then(|| (unite(de), unite(a))),
        },
        rang: rang.unsigned_abs(),
        sur: sur.unsigned_abs(),
    };
    *LU.lock().unwrap_or_else(PoisonError::into_inner) = Some(lu);
}

impl Clavier for DuTelephone {
    fn montrer(&self, genre: Genre) {
        // Jamais le clavier plein écran du paysage : il cacherait ce qu'on écrit.
        let options = ImeOptions::IME_FLAG_NO_FULLSCREEN;
        // **Multiligne** : sans ce drapeau, `GameTextInput` change Entrée en « action » et
        // filtre les sauts de ligne (lu dans `InputConnection`, `games-activity` 4.4.0). C'est
        // ce qu'il faut à une ligne, dont `MainActivity.onEditorAction` refait la touche
        // Entrée ; dans un nœud, Entrée va à la ligne, comme au bureau.
        let (genre, action, mut options) = match genre {
            Genre::Texte => (
                InputType::TYPE_CLASS_TEXT
                    | InputType::TYPE_TEXT_FLAG_MULTI_LINE
                    | InputType::TYPE_TEXT_FLAG_CAP_SENTENCES
                    | InputType::TYPE_TEXT_FLAG_AUTO_CORRECT,
                TextInputAction::None,
                options | ImeOptions::IME_FLAG_NO_ENTER_ACTION,
            ),
            Genre::Ligne => (InputType::TYPE_CLASS_TEXT, TextInputAction::Done, options),
            Genre::Nombre => (
                InputType::TYPE_CLASS_NUMBER | InputType::TYPE_NUMBER_FLAG_DECIMAL,
                TextInputAction::Done,
                options,
            ),
        };
        // **L'action se dit deux fois** (🐞 262) : `GameActivity` ne la range que dans
        // `actionId`, or un clavier la lit dans `imeOptions`. Sans elle, il croit qu'Entrée va
        // à la ligne, et efface d'abord ce qui est choisi : le nom proposé partait.
        options.set_action(action);
        let nombre = |bits: u32| jint::from_ne_bytes(bits.to_ne_bytes());
        let (genre, options) = (nombre(genre.bits()), nombre(options.bits()));
        self.0.sur_elle("clavier montré", |env, activite| {
            env.call_method(
                activite,
                jni::jni_str!("montrerLeClavier"),
                jni::jni_sig!("(III)V"),
                &[genre.into(), i32::from(action).into(), options.into()],
            )?;
            Ok(())
        });
    }

    fn ecrire(&self, envoi: Envoi<'_>) {
        let entier = |v: usize| jint::try_from(v).unwrap_or(jint::MAX);
        let long = |v: u64| jlong::try_from(v).unwrap_or(jlong::MAX);
        let (ancre, tete) = envoi.etat.selection;
        let mot = envoi.etat.composition;
        let (de, a) = mot.map_or((-1, -1), |(de, a)| (entier(de), entier(a)));
        self.0.sur_elle("clavier écrit", |env, activite| {
            let texte = env.new_string(&envoi.etat.texte)?;
            env.call_method(
                activite,
                jni::jni_str!("ecrireAuClavier"),
                jni::jni_sig!("(Ljava/lang/String;IIIIJJ)V"),
                &[
                    jni::JValue::from(&texte),
                    entier(ancre).into(),
                    entier(tete).into(),
                    de.into(),
                    a.into(),
                    long(envoi.numero).into(),
                    envoi.rang.map_or(-1, long).into(),
                ],
            )?;
            Ok(())
        });
    }

    fn cacher(&self) {
        self.0.appeler(jni::jni_str!("cacherLeClavier"), "clavier");
    }

    fn lire(&self) -> Lu {
        let lu = LU.lock().unwrap_or_else(PoisonError::into_inner);
        lu.clone().unwrap_or_default()
    }
}

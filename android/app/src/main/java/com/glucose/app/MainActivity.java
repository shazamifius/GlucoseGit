package com.glucose.app;

import android.app.ActivityManager;
import android.app.ApplicationExitInfo;
import android.app.PendingIntent;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.ComponentName;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageInstaller;
import android.content.res.AssetFileDescriptor;
import android.database.Cursor;
import android.graphics.Color;
import android.net.Uri;
import android.os.BatteryManager;
import android.os.Build;
import android.os.Bundle;
import android.os.StatFs;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.text.Editable;
import android.text.InputFilter;
import android.text.InputType;
import android.text.Selection;
import android.text.Spanned;
import android.util.Log;
import android.view.HapticFeedbackConstants;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.Toast;
import androidx.activity.EdgeToEdge;
import androidx.activity.OnBackPressedCallback;
import androidx.activity.SystemBarStyle;
import androidx.activity.result.ActivityResultLauncher;
import androidx.activity.result.PickVisualMediaRequest;
import androidx.activity.result.contract.ActivityResultContracts;
import androidx.core.content.ContextCompat;
import androidx.core.content.FileProvider;
import androidx.core.content.IntentCompat;
import androidx.core.graphics.Insets;
import androidx.core.view.WindowInsetsCompat;
import com.google.androidgamesdk.GameActivity;
import com.google.androidgamesdk.gametextinput.InputConnection;
import com.google.androidgamesdk.gametextinput.State;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * L'activité de Glucose : elle charge la bibliothèque Rust, dont `android_main` prend ensuite
 * tout en charge — la surface, les doigts, le clavier (fiche 54).
 *
 * Elle ne fait que ce que seul Java peut faire (PARTAGE-1, fiche 56) : ouvrir les fichiers
 * qu'une autre application partage vers Glucose, ou que le sélecteur de photos rend, et les
 * confier à Rust par leur descripteur. Aucune décision ici — ni ce qu'est une image, ni où
 * elle se pose.
 */
public class MainActivity extends GameActivity {
    static {
        System.loadLibrary("glucose_android");
    }

    /**
     * Un partage, confié à Rust : un descripteur par fichier (-1 s'il n'a pas pu s'ouvrir),
     * où le fichier commence dans ce descripteur, sa longueur (-1 : jusqu'au bout), le nom qu'il
     * porte (null s'il est inconnu, RECU-2), et le texte. Rust prend les descripteurs : c'est lui
     * qui les ferme. `numero` est celui de son annonce.
     */
    private static native void recevoirUnPartage(
            int[] fichiers, long[] debuts, long[] longueurs, String[] noms, String texte, long numero);

    /** Un partage commence : il se posera là où l'on est à cet instant, même si l'ouvrir et le lire durent. */
    private static native long annoncerUnPartage();

    /**
     * **Le dossier privé de Glucose** (VIDEO-ANDROID-2, fiche 172 § 5) : ce qu'il reçoit et qui
     * n'est pas une image — une vidéo partagée, copiée sans passer par la mémoire — y vit, hors
     * du cache que le système vide quand la place manque. Dit avant `super.onCreate`, qui lance
     * le fil de Glucose : un partage qui arrive avec le lancement le trouve déjà.
     */
    private static native void connaitreLeDossier(String dossier);

    /**
     * **« OK » du clavier, sur une ligne, est la touche Entrée** : winit jette l'action que
     * `GameActivity` lui en dit. Elle repart donc comme une touche, par le chemin de toutes.
     */
    @Override
    public void onEditorAction(int action) {
        onKeyDown(KeyEvent.KEYCODE_ENTER, new KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_ENTER));
        onKeyUp(KeyEvent.KEYCODE_ENTER, new KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_ENTER));
    }

    /** Ce que tient le clavier, à chaque changement : voir `Lu`, dans `plateforme/clavier.rs`. */
    private static native void recevoirLeClavier(
            String texte, int ancre, int tete, int de, int a, long rang, long sur);

    /** Ce que le clavier tient, son rang, et le dernier envoi pris : le fil de l'interface seul y touche. */
    private State tenu = new State("", 0, 0, -1, -1);

    private long rangDuClavier;
    private long dernierEnvoi;
    private boolean envoiEnCours;

    /** Le lien du clavier avec le texte : `GameActivity` le garde pour elle, sauf en le disant ici. */
    private InputConnection lien;

    @Override
    protected void setInputConnectionNative(long poignee, InputConnection lien) {
        this.lien = lien;
        super.setInputConnectionNative(poignee, lien);
    }

    /** **Chaque changement du clavier va droit à Glucose**, avec son rang ; puis `super` réveille sa boucle. */
    @Override
    public void stateChanged(State etat, boolean parti) {
        if (envoiEnCours) {
            return;
        }
        if (!pareils(etat, tenu)) {
            rangDuClavier++;
        }
        tenu = etat;
        recevoirLeClavier(
                etat.text,
                etat.selectionStart,
                etat.selectionEnd,
                etat.composingRegionStart,
                etat.composingRegionEnd,
                rangDuClavier,
                dernierEnvoi);
        super.stateChanged(etat, parti);
    }

    /**
     * **Glucose confie un texte au clavier** (CLAVIER-2) — s'il en est encore au rang d'où part
     * l'envoi, et si ce qu'il tient est bien ce que Glucose a lu : une lettre tapée entre-temps
     * l'emporte, et Glucose, qui la lit, recommence. Un rang négatif : une saisie neuve, toujours
     * prise.
     *
     * <p>Le mot que le clavier compose est de `de` à `a`, et le clavier continue de l'écrire. Sans
     * mot, il se relance : ce qu'il en disait encore se perd avec lui.
     */
    public void ecrireAuClavier(
            String ecrit, int ancre, int tete, int de, int a, long numero, long rang) {
        runOnUiThread(
                () -> {
                    Editable texte = lien.getEditable();
                    State tient = etatDe(texte);
                    if (rang >= 0 && (rang != rangDuClavier || !pareils(tient, tenu))) {
                        stateChanged(tient, false);
                        return;
                    }
                    boolean relancer = rang < 0 || (tient.composingRegionStart >= 0 && de < 0);
                    envoiEnCours = true;
                    try {
                        if (relancer) {
                            setTextInputState(new State(ecrit, ancre, tete, -1, -1));
                        } else {
                            poser(texte, new State(ecrit, ancre, tete, de, a));
                        }
                    } finally {
                        envoiEnCours = false;
                    }
                    rangDuClavier++;
                    dernierEnvoi = numero;
                    tenu = etatDe(texte);
                    stateChanged(tenu, false);
                });
    }

    /** Change le texte sous le clavier sans le relancer, comme un champ d'Android le fait. */
    private void poser(Editable texte, State voulu) {
        if (!voulu.text.contentEquals(texte)) {
            texte.replace(0, texte.length(), voulu.text);
        }
        int fin = texte.length();
        if (voulu.composingRegionStart >= 0) {
            lien.setComposingRegion(voulu.composingRegionStart, voulu.composingRegionEnd);
        }
        Selection.setSelection(
                texte, Math.min(voulu.selectionStart, fin), Math.min(voulu.selectionEnd, fin));
        State pose = etatDe(texte);
        getSystemService(InputMethodManager.class)
                .updateSelection(
                        mSurfaceView,
                        Math.min(pose.selectionStart, pose.selectionEnd),
                        Math.max(pose.selectionStart, pose.selectionEnd),
                        pose.composingRegionStart,
                        pose.composingRegionEnd);
    }

    private static State etatDe(Editable texte) {
        return new State(
                texte.toString(),
                Math.max(Selection.getSelectionStart(texte), 0),
                Math.max(Selection.getSelectionEnd(texte), 0),
                BaseInputConnection.getComposingSpanStart(texte),
                BaseInputConnection.getComposingSpanEnd(texte));
    }

    private static boolean pareils(State un, State autre) {
        return un.text.equals(autre.text)
                && un.selectionStart == autre.selectionStart
                && un.selectionEnd == autre.selectionEnd
                && un.composingRegionStart == autre.composingRegionStart
                && un.composingRegionEnd == autre.composingRegionEnd;
    }

    /** Sort le clavier, réglé sur ce qu'on écrit — dans la même file que ce qu'on lui confie. */
    public void montrerLeClavier(int genre, int action, int options) {
        runOnUiThread(
                () -> {
                    setImeEditorInfoFields(genre, action, options);
                    lien.setSoftKeyboardActive(true, 0);
                });
    }

    public void cacherLeClavier() {
        runOnUiThread(() -> lien.setSoftKeyboardActive(false, 0));
    }

    /** Ce que le clavier écrit va-t-il dans un champ d'une ligne ? */
    private boolean uneLigne() {
        return (getImeEditorInfo().inputType & InputType.TYPE_TEXT_FLAG_MULTI_LINE) == 0;
    }

    private boolean unMotSeCompose() {
        return lien != null && BaseInputConnection.getComposingSpanStart(lien.getEditable()) >= 0;
    }

    /**
     * **Un clavier qui ignore la déclaration valide quand même** : il écrit un saut de ligne, que
     * `games-activity` filtrait sans rien en dire. Seul, c'est la touche Entrée ; au milieu d'un
     * texte collé, une espace.
     */
    @Override
    protected InputEnabledSurfaceView createSurfaceView() {
        InputEnabledSurfaceView vue = new InputEnabledSurfaceView(this) {
            /** Entrée d'un vrai clavier finit-elle d'abord un mot que le clavier compose ? */
            private boolean finitUnMot;

            /**
             * Android montre d'abord les touches d'un vrai clavier à celui de l'écran. Entrée ne lui
             * revient que s'il compose un mot : en japonais, elle choisit ce mot.
             */
            @Override
            public boolean dispatchKeyEventPreIme(KeyEvent touche) {
                if (touche.getAction() == KeyEvent.ACTION_DOWN && touche.getRepeatCount() == 0) {
                    finitUnMot = unMotSeCompose();
                }
                return (!finitUnMot && entreeSurUneLigne(touche))
                        || super.dispatchKeyEventPreIme(touche);
            }

            @Override
            public InputConnection onCreateInputConnection(EditorInfo champ) {
                InputConnection lien = super.onCreateInputConnection(champ);
                if (lien != null && uneLigne()) {
                    lien.getEditable().setFilters(new InputFilter[] {MainActivity.this::surUneLigne});
                }
                return lien;
            }
        };
        // Lancé après une touche d'un vrai clavier, Android éclaircit la vue qui a le focus : Glucose
        // entier restait gris jusqu'à sa fermeture. Il montre lui-même où va le clavier.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            vue.setDefaultFocusHighlightEnabled(false);
        }
        return vue;
    }

    private CharSequence surUneLigne(
            CharSequence ecrit, int debut, int fin, Spanned avant, int de, int a) {
        String texte = ecrit.subSequence(debut, fin).toString();
        if (texte.equals("\n")) {
            onEditorAction(EditorInfo.IME_ACTION_DONE);
            // Rien ne s'écrit, et ce qui était choisi le reste.
            return avant.subSequence(de, a);
        }
        return texte.indexOf('\n') < 0 ? null : texte.replace('\n', ' ');
    }

    /**
     * **Entrée d'un vrai clavier va droit à Glucose, sur une ligne** : `InputConnection` en ferait
     * deux actions, à l'appui et au relâchement (lu dans `games-activity` 4.4.0), et la seconde
     * répondrait à la question d'après. Le clavier de l'écran, s'il la voit passer, efface d'abord ce
     * qui est choisi : le nom proposé partait. La touche retour, elle, suit le geste retour.
     */
    private boolean entreeSurUneLigne(KeyEvent touche) {
        int code = touche.getKeyCode();
        boolean entree = code == KeyEvent.KEYCODE_ENTER || code == KeyEvent.KEYCODE_NUMPAD_ENTER;
        if (!entree || !uneLigne()) {
            return false;
        }
        return touche.getAction() == KeyEvent.ACTION_DOWN
                ? onKeyDown(code, touche)
                : onKeyUp(code, touche);
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent touche) {
        if (touche.getKeyCode() == KeyEvent.KEYCODE_BACK) {
            return retourAuClavier(touche);
        }
        return entreeSurUneLigne(touche) || super.dispatchKeyEvent(touche);
    }

    /** **VIE-3** (fiche 173) : l'activité est détruite — Glucose finit, puis son processus part. */
    private static native void recevoirLaFin();

    /** **« Fermer la porte », touché dans la notification de la garde** (fiche 376), par
     *  {@link FermerLaPorte} : Rust ferme la porte par le chemin du menu. */
    static native void recevoirLaPorteFermee();

    /**
     * **La porte aux IA s'ouvre : la garde la tient** (🐞 141, option A, fiche 376) — le service au
     * premier plan {@link PorteOuverte}, pour qu'Android ne gèle pas Glucose quand on passe à
     * l'appli de l'IA. Appelé par Rust au geste « Ouvrir la porte » (ou à sa réouverture au
     * lancement) : Glucose est au premier plan, Android permet de lancer le service. La
     * notification se demande une fois ; refusée, le service tourne quand même.
     */
    public void ouvrirLaGarde() {
        runOnUiThread(() -> {
            if (Build.VERSION.SDK_INT >= 33
                    && checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS)
                            != android.content.pm.PackageManager.PERMISSION_GRANTED) {
                requestPermissions(
                        new String[] {android.Manifest.permission.POST_NOTIFICATIONS}, 141);
            }
            PorteOuverte.demandee = true;
            ContextCompat.startForegroundService(this, new Intent(this, PorteOuverte.class));
        });
    }

    /**
     * **La porte se ferme : la garde part** — jamais au-delà de la porte ouverte (fiche 376). Sur
     * le fil de l'interface, comme l'ouverture : une porte ouverte puis fermée aussitôt ne laisse
     * pas la garde se lancer après son arrêt.
     */
    public void fermerLaGarde() {
        runOnUiThread(() -> {
            PorteOuverte.demandee = false;
            stopService(new Intent(this, PorteOuverte.class));
        });
    }

    /**
     * Où en est une mise à jour confiée à Android (MAJ-ANDROID-1, fiche 58) : 1, il faut
     * autoriser Glucose à installer des applications ; 2, Android demande la confirmation ;
     * 3, l'installation a échoué, et `detail` dit pourquoi. Rust choisit les mots.
     */
    static native void recevoirLInstallation(int etat, String detail);

    /** L'APK qui attend que l'utilisateur autorise Glucose à installer : il repart au retour. */
    private String apkEnAttente;

    /** Les marges du système, en pixels : les barres et l'encoche, puis le clavier (BORD-1). */
    private static native void recevoirLesMarges(
            int gauche, int haut, int droite, int bas, int clavier, int gesteGauche, int gesteDroite);

    /**
     * **Le sélecteur de photos du système** (fiche 56) : celui d'Android 13 et après, ou celui
     * que les services de Google y ajoutent depuis Android 4.4 ; à défaut, le sélecteur de
     * documents. Aucune permission de lire tout le stockage. Ce qu'on y choisit suit le chemin
     * d'un partage.
     */
    private final ActivityResultLauncher<PickVisualMediaRequest> selecteur =
            registerForActivityResult(
                    new ActivityResultContracts.PickMultipleVisualMedia(),
                    choisies -> {
                        if (!choisies.isEmpty()) {
                            new Thread(() -> ouvrir(choisies, null), "selecteur").start();
                        }
                    });

    /** Ouvre le sélecteur de photos, les vidéos comprises (fiche 172 § 6 : elles reviennent
     *  comme un partage, copiées sans passer par la mémoire). Appelé par Rust, du fil de
     *  Glucose : on passe à celui de l'interface, le seul d'où une activité se lance. */
    public void choisirDesImages() {
        runOnUiThread(
                () -> selecteur.launch(
                        new PickVisualMediaRequest.Builder()
                                .setMediaType(
                                        ActivityResultContracts.PickVisualMedia.ImageAndVideo.INSTANCE)
                                .build()));
    }

    /** **Le sélecteur de fichiers du système** : l'appareil, Drive, une clé ; plusieurs à la fois. Ce
     *  qu'on y choisit suit le chemin d'un partage. */
    private final ActivityResultLauncher<String[]> selecteurDeFichiers =
            registerForActivityResult(
                    new ActivityResultContracts.OpenMultipleDocuments(),
                    choisis -> {
                        if (!choisis.isEmpty()) {
                            new Thread(() -> ouvrir(choisis, null), "selecteur").start();
                        }
                    });

    /** Ouvre le sélecteur de fichiers. Appelé par Rust, du fil de Glucose. */
    public void choisirDesFichiers() {
        runOnUiThread(() -> {
            try {
                selecteurDeFichiers.launch(new String[] {"*/*"});
            } catch (ActivityNotFoundException e) {
                Toast.makeText(this, "Ce téléphone n'a pas de sélecteur de fichiers", Toast.LENGTH_LONG)
                        .show();
            }
        });
    }

    /**
     * **La batterie**, telle qu'Android la dit à tous (l'intention qu'il garde,
     * `ACTION_BATTERY_CHANGED`) : le niveau, l'échelle, et la prise qui la charge. Rust en fait
     * un pourcentage (fiche 58). `null` si le système ne dit rien. Appelé par Rust, du fil du
     * journal technique.
     */
    public int[] lireLaBatterie() {
        Intent etat = ContextCompat.registerReceiver(
                this, null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED),
                ContextCompat.RECEIVER_NOT_EXPORTED);
        if (etat == null) {
            return null;
        }
        return new int[] {
            etat.getIntExtra(BatteryManager.EXTRA_LEVEL, -1),
            etat.getIntExtra(BatteryManager.EXTRA_SCALE, -1),
            etat.getIntExtra(BatteryManager.EXTRA_PLUGGED, -1),
        };
    }

    /**
     * **La place du dossier privé de Glucose** (REPRISE-1, fiche 72) : les octets libres, puis
     * le total — là où ses documents et ses brouillons s'écrivent. Appelé par Rust, au
     * lancement.
     */
    public long[] lireLaPlace() {
        StatFs place = new StatFs(getFilesDir().getPath());
        return new long[] {place.getAvailableBytes(), place.getTotalBytes()};
    }

    /**
     * **Comment le système a fermé les derniers processus de Glucose** (SORTIE-1, fiche 72),
     * tel qu'Android le garde depuis la version 11 : sept nombres par mort — le processus,
     * l'instant, la raison, le code de sortie ou le signal, l'importance, la mémoire (PSS et
     * RSS, en kibioctets). Sa description, un texte du système, ne part pas. `null` avant
     * Android 11. Appelé par Rust, au lancement, du fil de Glucose.
     */
    public long[] lireLesSorties() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
            return null;
        }
        ActivityManager gestionnaire = getSystemService(ActivityManager.class);
        if (gestionnaire == null) {
            return null;
        }
        List<ApplicationExitInfo> morts =
                gestionnaire.getHistoricalProcessExitReasons(null, 0, 0);
        long[] v = new long[morts.size() * 7];
        for (int i = 0; i < morts.size(); i++) {
            ApplicationExitInfo m = morts.get(i);
            v[i * 7] = m.getPid();
            v[i * 7 + 1] = m.getTimestamp();
            v[i * 7 + 2] = m.getReason();
            v[i * 7 + 3] = m.getStatus();
            v[i * 7 + 4] = m.getImportance();
            v[i * 7 + 5] = m.getPss();
            v[i * 7 + 6] = m.getRss();
        }
        return v;
    }

    /**
     * **La feuille de partage** (PARTAGE-2, fiche 63) : un fichier que Glucose vient d'écrire —
     * un export, une image enregistrée — offert aux autres applications (Fichiers, la galerie,
     * Discord, Drive), comme Procreate et Concepts exportent. Le fichier vit dans le dossier
     * privé de Glucose ; `FileProvider` en donne une adresse que l'application choisie a le
     * droit de lire, et rien d'autre. Appelé par Rust, du fil de Glucose. Plusieurs fichiers :
     * leurs chemins, un par ligne.
     */
    public void partagerUnFichier(String chemins, String type) {
        runOnUiThread(() -> {
            try {
                ArrayList<Uri> adresses = new ArrayList<>();
                for (String chemin : chemins.split("\n")) {
                    adresses.add(FileProvider.getUriForFile(
                            this, getPackageName() + ".fichiers", new File(chemin)));
                }
                boolean seul = adresses.size() == 1;
                Intent envoi = new Intent(seul ? Intent.ACTION_SEND : Intent.ACTION_SEND_MULTIPLE)
                        .setType(type)
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                if (seul) {
                    envoi.putExtra(Intent.EXTRA_STREAM, adresses.get(0));
                } else {
                    envoi.putParcelableArrayListExtra(Intent.EXTRA_STREAM, adresses);
                }
                // Le droit de lire passe par le `ClipData` depuis Android 10 : sans lui, la
                // feuille montre l'aperçu, et l'application choisie reçoit une adresse fermée.
                ClipData droits = ClipData.newRawUri(null, adresses.get(0));
                for (Uri autre : adresses.subList(1, adresses.size())) {
                    droits.addItem(new ClipData.Item(autre));
                }
                envoi.setClipData(droits);
                Intent feuille = Intent.createChooser(envoi, null);
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                    // Glucose reçoit tout fichier, mais n'ouvre pas les siens : il ne se propose pas.
                    feuille.putExtra(
                            Intent.EXTRA_EXCLUDE_COMPONENTS,
                            new ComponentName[] {new ComponentName(this, MainActivity.class)});
                }
                startActivity(feuille);
            } catch (Exception e) {
                android.util.Log.e("Glucose", "partage impossible : " + e);
            }
        });
    }

    /**
     * **Le presse-papiers du système** (fiche 171), pris sur le fil de l'interface : le premier
     * `getSystemService` d'un fil sans `Looper` plante sous Android 8.1. Les appels au service qui
     * suivent sont permis de tout fil — Rust les fait du sien.
     */
    private volatile ClipboardManager presse;

    /**
     * **Écrit un seul élément** dans le presse-papiers : ce texte et l'adresse de cette image
     * ensemble — une zone de texte qui colle concatène chaque élément, et y écrirait une adresse.
     * L'étiquette porte la date du lot de Glucose. Appelé par Rust ; Rust décide de tout.
     */
    public void ecrireLePressePapiers(String etiquette, String texte, String image) {
        Uri adresse = image == null
                ? null
                : FileProvider.getUriForFile(this, getPackageName() + ".fichiers", new File(image));
        List<String> types = new ArrayList<>();
        if (texte != null || adresse == null) {
            types.add(ClipDescription.MIMETYPE_TEXT_PLAIN);
        }
        if (adresse != null) {
            types.add("image/png");
        }
        ClipData.Item element = new ClipData.Item(
                texte == null && adresse == null ? "" : texte, null, adresse);
        presse.setPrimaryClip(new ClipData(etiquette, types.toArray(new String[0]), element));
    }

    /** **L'étiquette** de ce que porte le presse-papiers, sans lire ses données : Android 12 ne
     *  dit rien. `null` s'il ne porte rien. Appelé par Rust. */
    public String lireLEtiquette() {
        ClipDescription description = presse.getPrimaryClipDescription();
        CharSequence etiquette = description == null ? null : description.getLabel();
        return etiquette == null ? null : etiquette.toString();
    }

    /** **Porte-t-il un texte ?** Sans lire ses données, comme l'étiquette. Une adresse (`text/uri-list`) n'en est pas un.
     *  Appelé par Rust. */
    public boolean porteUnTexte() {
        ClipDescription description = presse.getPrimaryClipDescription();
        return description != null
                && (description.hasMimeType(ClipDescription.MIMETYPE_TEXT_PLAIN)
                        || description.hasMimeType(ClipDescription.MIMETYPE_TEXT_HTML));
    }

    /** **Porte-t-il quoi que ce soit ?** Sans lire ses données non plus : Android n'affiche rien. Le menu du vide montre alors
     *  « Coller » (fiche 744). Appelé par Rust. */
    public boolean porteQuelqueChose() {
        return presse.getPrimaryClipDescription() != null;
    }

    /**
     * **Ce que porte le presse-papiers** : ses adresses ouvertes si `ouvrir` (trois nombres
     * chacune, comme `ouvrirLesAdresses`), puis le texte du premier élément qui en a un — une
     * adresse seule n'en a pas —, puis leurs noms (`lesNoms`, RECU-2). `null` s'il ne porte rien.
     * Appelé par Rust.
     */
    public Object[] lireLePressePapiers(boolean ouvrir) {
        ClipData clip = presse.getPrimaryClip();
        if (clip == null) {
            return null;
        }
        List<Uri> adresses = new ArrayList<>();
        String texte = null;
        for (int i = 0; i < clip.getItemCount(); i++) {
            ClipData.Item element = clip.getItemAt(i);
            if (element.getUri() != null) {
                adresses.add(element.getUri());
            }
            CharSequence t = element.getText();
            if (t == null && element.getUri() == null) {
                t = element.coerceToText(this);
            }
            if (texte == null && t != null) {
                texte = t.toString();
            }
        }
        List<Uri> ouvertes = ouvrir ? adresses : new ArrayList<>();
        return new Object[] {ouvrirLesAdresses(ouvertes), texte, lesNoms(ouvertes)};
    }

    /** **Ouvre une vidéo** (VIDEO-ANDROID-1, fiche 172) : `LecteurVideo`, que Rust lit. Appelé
     *  par Rust, du fil de la vidéo — une classe à nous ne se trouve pas de ce fil-là. */
    public LecteurVideo ouvrirUneVideo(String chemin, long debut, long longueur, boolean son) {
        return LecteurVideo.ouvrir(chemin, debut, longueur, son);
    }

    /** **La première image d'une vidéo** (fiche 172), comme `LecteurVideo.imageFixe`. Appelé
     *  par Rust, du fil de l'atelier. */
    public int[] imageDUneVideo(String chemin, long debut, long longueur) {
        return LecteurVideo.imageFixe(chemin, debut, longueur);
    }

    /** **L'appui long a pris** (fiche 57) : le doigt le sent, comme partout sous Android — et
     *  selon le réglage de vibration de l'utilisateur. Appelé par Rust, du fil de Glucose. */
    public void sentirLAppui() {
        runOnUiThread(
                () -> getWindow().getDecorView()
                        .performHapticFeedback(HapticFeedbackConstants.LONG_PRESS));
    }

    /**
     * **Confie une mise à jour à Android** (MAJ-ANDROID-1, fiche 58) : l'APK est déjà vérifié
     * par Rust — sa signature de Glucose — ; Android vérifie la sienne, celle de la clé de
     * Glucose pour Android, puis demande à l'utilisateur et remplace Glucose. Appelé par Rust,
     * du fil qui a téléchargé.
     */
    public void installerUnApk(String chemin) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O
                && !getPackageManager().canRequestPackageInstalls()) {
            // Une fois pour toutes : la page où l'utilisateur autorise Glucose. Au retour
            // (`onResume`), l'installation repart.
            apkEnAttente = chemin;
            recevoirLInstallation(1, null);
            runOnUiThread(() -> startActivity(new Intent(
                    Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:" + getPackageName()))));
            return;
        }
        new Thread(() -> confier(chemin), "installation").start();
    }

    /** Écrit l'APK dans une session de `PackageInstaller`, et la remet au système. */
    private void confier(String chemin) {
        try {
            PackageInstaller installeur = getPackageManager().getPackageInstaller();
            PackageInstaller.SessionParams reglages =
                    new PackageInstaller.SessionParams(
                            PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            reglages.setAppPackageName(getPackageName());
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                // Sans confirmation là où Android le permet (12 et après) : une application
                // qui se met à jour elle-même, et le déclare (le manifeste). L'accord est déjà
                // donné, à la question de Glucose. Sinon, Android demande.
                reglages.setRequireUserAction(
                        PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
            }
            int numero = installeur.createSession(reglages);
            File apk = new File(chemin);
            try (PackageInstaller.Session session = installeur.openSession(numero)) {
                try (InputStream lu = new FileInputStream(apk);
                        OutputStream ecrit = session.openWrite("glucose.apk", 0, apk.length())) {
                    byte[] tampon = new byte[1 << 16];
                    int n;
                    while ((n = lu.read(tampon)) > 0) {
                        ecrit.write(tampon, 0, n);
                    }
                    session.fsync(ecrit);
                }
                Intent retour = new Intent(this, SuivreLInstallation.class);
                int drapeaux = PendingIntent.FLAG_UPDATE_CURRENT;
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                    // Le système écrit l'état dans l'intention : elle doit pouvoir changer.
                    drapeaux |= PendingIntent.FLAG_MUTABLE;
                }
                PendingIntent suite = PendingIntent.getBroadcast(this, 0, retour, drapeaux);
                session.commit(suite.getIntentSender());
            }
        } catch (Exception e) {
            recevoirLInstallation(3, e.toString());
        }
    }

    /** L'activité à l'écran, s'il y en a une ; et la confirmation qui attend qu'elle y revienne. Fil de l'interface. */
    private static MainActivity devant;
    private static Intent aConfirmer;

    /**
     * **La confirmation d'Android s'ouvre par-dessus Glucose**, donnée par {@link SuivreLInstallation}. Depuis
     * l'arrière-plan, Android refuse d'ouvrir une page : elle attend alors le retour ({@link #onResume}).
     */
    static void confirmer(Intent demande) {
        recevoirLInstallation(2, null);
        if (devant == null) {
            aConfirmer = demande;
        } else {
            devant.startActivity(demande);
        }
    }

    @Override
    protected void onPause() {
        devant = null;
        super.onPause();
    }

    /** De retour à l'écran : la confirmation en attente s'ouvre ; et si l'utilisateur vient d'autoriser Glucose à
     *  installer, l'APK en attente repart. */
    @Override
    protected void onResume() {
        super.onResume();
        devant = this;
        if (aConfirmer != null) {
            Intent demande = aConfirmer;
            aConfirmer = null;
            startActivity(demande);
        }
        if (apkEnAttente != null
                && (Build.VERSION.SDK_INT < Build.VERSION_CODES.O
                        || getPackageManager().canRequestPackageInstalls())) {
            String chemin = apkEnAttente;
            apkEnAttente = null;
            new Thread(() -> confier(chemin), "installation").start();
        }
    }

    /** **VIE-3** (fiche 173) : le retour, ou un réglage du système, détruit l'activité.
     *  `GameActivity` attend alors que le fil de Glucose sorte, et `winit` ne le lui dit pas :
     *  Glucose finit d'abord, puis son processus part. */
    @Override
    protected void onDestroy() {
        recevoirLaFin();
        super.onDestroy();
    }

    @Override
    protected void onCreate(Bundle etat) {
        // **Bord à bord, partout** (BORD-1, fiche 57) : Android 15 et 16 l'imposent à la cible
        // 36 ; le même chemin sur chaque téléphone. Glucose est sombre : icônes claires.
        EdgeToEdge.enable(
                this,
                SystemBarStyle.dark(Color.TRANSPARENT),
                SystemBarStyle.dark(Color.TRANSPARENT));
        // Avant `super.onCreate`, qui lance le fil de Glucose : il trouve le service pris et
        // le dossier connu.
        presse = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
        connaitreLeDossier(getFilesDir().getPath());
        super.onCreate(etat);
        getOnBackPressedDispatcher().addCallback(this, retour);
        // Une activité recréée (le système avait tué Glucose), ou rouverte depuis les
        // applications récentes, reçoit l'intention d'origine une seconde fois : le partage
        // ne doit pas se poser deux fois — sauf si Glucose a été tué avant de l'avoir reçu (🐞 470).
        boolean rejouee = (getIntent().getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0;
        boolean interrompu = PARTAGES_EN_COURS.get() == 0 && partageEnCours().delete();
        if ((etat == null && !rejouee) || interrompu) {
            recevoir(getIntent());
        }
    }

    /** Un geste retour que Glucose prend : il referme ce qui est ouvert, au tour de boucle suivant. */
    private static native void recevoirLeRetour();

    /** **Le geste retour** (🐞 249). Actif, Android l'appelle ; inactif, c'est Android qui quitte
     *  Glucose, et l'annonce sous le doigt. Glucose le dit d'avance, à chaque fois que cela change. */
    private final OnBackPressedCallback retour = new OnBackPressedCallback(false) {
        @Override
        public void handleOnBackPressed() {
            recevoirLeRetour();
        }
    };

    /** Appelé par Glucose, de son fil : quelque chose est ouvert. */
    public void prendreLeRetour() {
        runOnUiThread(() -> retour.setEnabled(true));
    }

    /** Appelé par Glucose, de son fil : plus rien n'est ouvert. */
    public void laisserLeRetour() {
        runOnUiThread(() -> retour.setEnabled(false));
    }

    /** Avant Android 13, le retour est une touche, que `GameActivity` donnerait à `winit`, et qui
     *  s'y perdrait : elle passe par le même chemin que le geste ({@link #dispatchKeyEvent}). */
    private boolean retourAuClavier(KeyEvent touche) {
        if (touche.getAction() == KeyEvent.ACTION_UP && !touche.isCanceled()) {
            getOnBackPressedDispatcher().onBackPressed();
        }
        return true;
    }

    /** **Les marges du système** (BORD-1) : `GameActivity` en fait ce qu'elle en fait, et Rust
     *  les reçoit — la barre d'état, la navigation, l'encoche, et le clavier, qui recouvre la
     *  fenêtre au lieu de la rétrécir en bord à bord. */
    @Override
    public WindowInsetsCompat onApplyWindowInsets(View vue, WindowInsetsCompat marges) {
        WindowInsetsCompat rendu = super.onApplyWindowInsets(vue, marges);
        Insets barres = marges.getInsets(
                WindowInsetsCompat.Type.systemBars() | WindowInsetsCompat.Type.displayCutout());
        Insets clavier = marges.getInsets(WindowInsetsCompat.Type.ime());
        // La bande d'où part le geste retour (🐞 249) : zéro quand le retour est un bouton.
        Insets gestes = marges.getInsets(WindowInsetsCompat.Type.systemGestures());
        recevoirLesMarges(
                barres.left, barres.top, barres.right, barres.bottom, clavier.bottom,
                gestes.left, gestes.right);
        return rendu;
    }

    /** Glucose était déjà ouvert (`singleTask`) : le partage arrive ici. */
    @Override
    protected void onNewIntent(Intent intention) {
        super.onNewIntent(intention);
        setIntent(intention);
        recevoir(intention);
    }

    /** Les partages que ce processus lit en ce moment. */
    private static final AtomicInteger PARTAGES_EN_COURS = new AtomicInteger();

    /** **Un partage se lit** (🐞 470) : ce fichier vit de l'intention reçue à sa remise à Rust. Le trouver au lancement,
     *  c'est savoir que Glucose a été tué entre les deux, et que l'intention rejouée n'a rien posé. */
    private File partageEnCours() {
        return new File(getNoBackupFilesDir(), "partage-en-cours");
    }

    private void recevoir(Intent intention) {
        String action = intention.getAction();
        List<Uri> adresses = new ArrayList<>();
        if (Intent.ACTION_SEND.equals(action)) {
            Uri une = IntentCompat.getParcelableExtra(intention, Intent.EXTRA_STREAM, Uri.class);
            if (une != null) {
                adresses.add(une);
            }
        } else if (Intent.ACTION_SEND_MULTIPLE.equals(action)) {
            List<Uri> plusieurs = IntentCompat.getParcelableArrayListExtra(
                    intention, Intent.EXTRA_STREAM, Uri.class);
            if (plusieurs != null) {
                adresses.addAll(plusieurs);
            }
        } else if (Intent.ACTION_VIEW.equals(action) && intention.getData() != null) {
            // « Ouvrir avec Glucose », depuis Fichiers ou une pièce jointe (🐞 470) : le même chemin qu'un partage.
            adresses.add(intention.getData());
        } else {
            return;
        }
        CharSequence texte = intention.getCharSequenceExtra(Intent.EXTRA_TEXT);
        String leTexte = texte == null ? null : texte.toString();
        // Ouvrir un fichier peut attendre (une photo encore dans le nuage) : jamais sur le fil
        // de l'interface. La permission de lire vaut tant que l'activité vit.
        PARTAGES_EN_COURS.incrementAndGet();
        try {
            partageEnCours().createNewFile();
        } catch (IOException e) {
            Log.w("Glucose", "partage : " + e);
        }
        new Thread(() -> {
            try {
                ouvrir(adresses, leTexte);
            } finally {
                if (PARTAGES_EN_COURS.decrementAndGet() == 0) {
                    partageEnCours().delete();
                }
            }
        }, "partage").start();
    }

    /** Glucose ouvre-t-il cette adresse pour une autre application ? Rust décide : jamais un chemin
     *  (`file://`), jamais un fichier de Glucose lui-même. */
    private static native boolean adresseAdmise(String schema, String autorite, String paquet);

    /** Ouvre chaque fichier comme `openInputStream` l'ouvrirait, et confie le tout à Rust. */
    private void ouvrir(List<Uri> adresses, String texte) {
        long numero = annoncerUnPartage();
        long[] ouverts = ouvrirLesAdresses(adresses);
        int n = adresses.size();
        int[] fichiers = new int[n];
        long[] debuts = new long[n];
        long[] longueurs = new long[n];
        for (int i = 0; i < n; i++) {
            fichiers[i] = (int) ouverts[i * 3];
            debuts[i] = ouverts[i * 3 + 1];
            longueurs[i] = ouverts[i * 3 + 2];
        }
        recevoirUnPartage(fichiers, debuts, longueurs, lesNoms(adresses), texte, numero);
    }

    /**
     * **Le nom de chaque fichier** chez l'application qui le partage (`DISPLAY_NAME`, RECU-2) :
     * une vidéo reçue garde le sien — `partage.mp4` ne disait rien. Null si le fournisseur ne le
     * dit pas ; jamais le type, que ses octets disent.
     */
    private String[] lesNoms(List<Uri> adresses) {
        String[] noms = new String[adresses.size()];
        String[] colonne = {OpenableColumns.DISPLAY_NAME};
        for (int i = 0; i < adresses.size(); i++) {
            try (Cursor c = getContentResolver().query(adresses.get(i), colonne, null, null, null)) {
                if (c != null && c.moveToFirst() && !c.isNull(0)) {
                    noms[i] = c.getString(0);
                }
            } catch (Exception e) {
                // Sans nom, la copie s'appelle « partage ».
            }
        }
        return noms;
    }

    /**
     * **Ouvre ces adresses** : trois nombres chacune — le descripteur, détaché pour Rust (-1 si
     * le système refuse, ou Glucose), son début et sa longueur, ceux de l'`AssetFileDescriptor`.
     * **La seule porte par où une adresse venue d'ailleurs s'ouvre** : un partage, un choix, un
     * collage (🐞 313) y sont jugés de la même façon.
     */
    private long[] ouvrirLesAdresses(List<Uri> adresses) {
        long[] ouverts = new long[adresses.size() * 3];
        for (int i = 0; i < adresses.size(); i++) {
            ouverts[i * 3] = -1;
            Uri a = adresses.get(i);
            if (a == null || !adresseAdmise(a.getScheme(), a.getAuthority(), getPackageName())) {
                continue;
            }
            try (AssetFileDescriptor afd = getContentResolver().openAssetFileDescriptor(a, "r")) {
                if (afd != null) {
                    ouverts[i * 3 + 1] = afd.getStartOffset();
                    ouverts[i * 3 + 2] = afd.getDeclaredLength();
                    ouverts[i * 3] = afd.getParcelFileDescriptor().detachFd();
                }
            } catch (Exception e) {
                // Rust le comptera parmi les illisibles, et le compte-rendu le dira.
            }
        }
        return ouverts;
    }
}

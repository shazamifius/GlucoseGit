package essai.clavier;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.inputmethodservice.InputMethodService;
import android.os.Handler;
import android.util.Log;
import android.view.View;
import android.view.inputmethod.InputConnection;
import android.widget.TextView;

/**
 * <b>Un clavier qui compose, et que l'essai commande</b> : à chaque lettre il redit son mot entier
 * (`setComposingText`), comme le clavier de Google ; un curseur qui quitte le mot le lui fait laisser.
 * `input text`, lui, envoie des touches et ne compose rien.
 *
 * <p>`essai.TAPE --es t <texte> --ei ms <pas>` tape une lettre par pas ; `essai.DIS` écrit au journal ce que le
 * champ tient, entre crochets.
 */
public class Compose extends InputMethodService {
    private final Handler fil = new Handler(android.os.Looper.getMainLooper());
    private String mot = "";

    private final BroadcastReceiver ordres =
            new BroadcastReceiver() {
                @Override
                public void onReceive(Context c, Intent i) {
                    if (i.getAction().equals("essai.DIS")) {
                        dire();
                    } else {
                        taper(i.getStringExtra("t").replace('_', ' '), 0, i.getIntExtra("ms", 60));
                    }
                }
            };

    private void taper(String texte, int rang, int pas) {
        if (rang == texte.length()) {
            Log.i("ESSAI", "fini");
            return;
        }
        fil.postDelayed(() -> taper(texte, rang + 1, pas), pas);
        InputConnection lien = getCurrentInputConnection();
        char lettre = texte.charAt(rang);
        if (lien == null) {
            Log.i("ESSAI", "aucun champ pour " + lettre);
        } else if (Character.isLetterOrDigit(lettre)) {
            mot += lettre;
            lien.setComposingText(mot, 1);
        } else {
            mot = "";
            lien.beginBatchEdit();
            lien.finishComposingText();
            lien.commitText(String.valueOf(lettre), 1);
            lien.endBatchEdit();
        }
    }

    private void dire() {
        InputConnection lien = getCurrentInputConnection();
        String avant = lien.getTextBeforeCursor(1 << 20, 0).toString();
        String apres = lien.getTextAfterCursor(1 << 20, 0).toString();
        // Le journal d'Android coupe une ligne à 4 000 lettres : ce qui précède « | » ne se dit pas.
        String tout = avant + apres;
        int devant = tout.lastIndexOf('|') + 1;
        long poses = tout.substring(0, devant).chars().filter(c -> c == '#').count();
        // Ce qui était déjà là n'est fait que de « mmmmm » ; le bord de ce que le clavier en tient peut couper le premier.
        String[] mots = tout.substring(0, devant).replace("#", "").split(" ");
        long abimes = java.util.Arrays.stream(mots).skip(1).filter(m -> !m.equals("mmmmm") && !m.equals("|")).count();
        Log.i("ESSAI", "devant : " + poses + " collages, " + abimes + " mots abîmés");
        Log.i("ESSAI", "tient [" + tout.substring(devant) + "]");
    }

    @Override
    public void onUpdateSelection(int d0, int f0, int debut, int fin, int motDe, int motA) {
        super.onUpdateSelection(d0, f0, debut, fin, motDe, motA);
        if (!mot.isEmpty() && (debut != motA || fin != motA)) {
            mot = "";
            InputConnection lien = getCurrentInputConnection();
            if (lien != null) {
                lien.finishComposingText();
            }
        }
    }

    @Override
    public void onStartInput(android.view.inputmethod.EditorInfo champ, boolean relance) {
        super.onStartInput(champ, relance);
        Log.i("ESSAI", "champ, relance " + relance);
        mot = "";
    }

    @Override
    public void onCreate() {
        super.onCreate();
        IntentFilter filtre = new IntentFilter("essai.TAPE");
        filtre.addAction("essai.DIS");
        registerReceiver(ordres, filtre, Context.RECEIVER_EXPORTED);
    }

    @Override
    public View onCreateInputView() {
        TextView vue = new TextView(this);
        vue.setText("clavier d'essai");
        vue.setHeight(200);
        return vue;
    }

    @Override
    public boolean onEvaluateInputViewShown() {
        super.onEvaluateInputViewShown();
        return true;
    }
}

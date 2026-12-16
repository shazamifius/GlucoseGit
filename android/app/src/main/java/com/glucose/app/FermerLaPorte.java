package com.glucose.app;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/**
 * **« Fermer la porte », touché dans la notification de la garde** (fiche 376) : Rust ferme la
 * porte par le chemin du menu, et la garde part avec elle.
 */
public class FermerLaPorte extends BroadcastReceiver {
    @Override
    public void onReceive(Context contexte, Intent intention) {
        MainActivity.recevoirLaPorteFermee();
    }
}

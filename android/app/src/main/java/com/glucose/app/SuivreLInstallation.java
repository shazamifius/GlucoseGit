package com.glucose.app;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;

import androidx.core.content.IntentCompat;

/**
 * **Ce qu'Android dit d'une mise à jour qu'on lui a confiée** (MAJ-ANDROID-1, fiche 58) : demander, ou dire pourquoi
 * elle a échoué. Fermé aux autres applications (`exported="false"`) : la demande de confirmation qu'il apporte est une
 * intention que Glucose lance, et l'activité, ouverte à tous, ne doit jamais en accepter une (🐞 300).
 */
public class SuivreLInstallation extends BroadcastReceiver {
    @Override
    public void onReceive(Context contexte, Intent intention) {
        int etat = intention.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (etat == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent demande = IntentCompat.getParcelableExtra(intention, Intent.EXTRA_INTENT, Intent.class);
            if (demande != null) {
                MainActivity.confirmer(demande);
            }
        } else if (etat != PackageInstaller.STATUS_SUCCESS) {
            MainActivity.recevoirLInstallation(3, intention.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
        }
    }
}

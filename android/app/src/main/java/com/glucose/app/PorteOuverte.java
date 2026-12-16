package com.glucose.app;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;
import androidx.core.app.NotificationCompat;
import androidx.core.app.ServiceCompat;

/**
 * **La garde de la porte** (🐞 141, option A, fiche 376) : un service au premier plan, de type
 * `specialUse`, tant que la porte aux IA publiques est ouverte — jamais au-delà. Sans lui, Android
 * gèle Glucose dès qu'on passe à une autre appli (l'appli Claude), et la porte se ferme. Sa
 * notification dit que la porte est ouverte, et son bouton « Fermer la porte » la ferme par le
 * chemin du menu ({@link FermerLaPorte}). Lancé et arrêté par Rust ({@code ouvrirLaGarde},
 * {@code fermerLaGarde} de {@link MainActivity}), il ne fait rien d'autre : le lien vit dans Glucose.
 */
public class PorteOuverte extends Service {
    private static final String CANAL = "porte";
    private static final int NUMERO = 141;

    /**
     * **Glucose a demandé la garde, dans ce processus** : posé par {@code ouvrirLaGarde}, retiré
     * par {@code fermerLaGarde}. Quand Glucose meurt porte ouverte (un plantage, un manque de
     * mémoire), Android relance ce service seul dans un processus neuf, sans Glucose : la
     * notification dirait une porte ouverte que plus rien ne tient, et son bouton n'aurait
     * personne pour l'entendre. Un processus neuf ne l'a jamais posé : le service s'y arrête
     * aussitôt.
     */
    static volatile boolean demandee;

    @Override
    public int onStartCommand(Intent intention, int drapeaux, int numero) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            NotificationChannel canal = new NotificationChannel(
                    CANAL, "La porte aux IA", NotificationManager.IMPORTANCE_LOW);
            canal.setDescription("Dit que ta porte aux IA publiques est ouverte.");
            getSystemService(NotificationManager.class).createNotificationChannel(canal);
        }
        PendingIntent fermer = PendingIntent.getBroadcast(
                this, 0, new Intent(this, FermerLaPorte.class), PendingIntent.FLAG_IMMUTABLE);
        PendingIntent revenir = PendingIntent.getActivity(
                this, 0, new Intent(this, MainActivity.class), PendingIntent.FLAG_IMMUTABLE);
        Notification note = new NotificationCompat.Builder(this, CANAL)
                .setSmallIcon(R.drawable.icone)
                .setContentTitle("Ta porte aux IA est ouverte")
                .setContentText("Glucose reste éveillé pour l'IA que tu as autorisée.")
                .setContentIntent(revenir)
                .setOngoing(true)
                .addAction(0, "Fermer la porte", fermer)
                .build();
        int type = Build.VERSION.SDK_INT >= 34 ? ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE : 0;
        ServiceCompat.startForeground(this, NUMERO, note, type);
        // Après startForeground, jamais avant : un service lancé au premier plan qui s'arrête sans
        // l'avoir appelé fait planter son processus (essayé au téléphone virtuel).
        if (!demandee) {
            stopSelf();
        }
        // Tué par le système, il ne repart pas seul : la porte se rouvre avec Glucose.
        return START_NOT_STICKY;
    }

    @Override
    public IBinder onBind(Intent intention) {
        return null;
    }
}

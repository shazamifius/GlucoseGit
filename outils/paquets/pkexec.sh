# Le vrai `pkexec` dans un conteneur (🐞 158, la 2e condition du chef, fiche 391 § 4) — lu par
# une_forme.sh pour le .deb et le .rpm. Un conteneur n'a ni systemd ni bus système : on démarre
# le bus et polkitd à la main, on crée un compte ordinaire « essai », et `autoriser_essai` lui
# donne l'accord de polkit pour `pkexec` (l'action par défaut, org.freedesktop.policykit.exec),
# comme le ferait son mot de passe dans la fenêtre d'autorisation.

mkdir -p /run/dbus
dbus-uuidgen --ensure 2> /dev/null || true
dbus-daemon --system --fork
POLKITD="$(ls /usr/libexec/polkitd /usr/lib/polkit-1/polkitd /usr/libexec/polkit-1/polkitd 2> /dev/null | head -1)"
[ -n "$POLKITD" ] || { echo "::error::$FORME : polkitd introuvable"; exit 1; }
"$POLKITD" --no-debug > /tmp/polkitd.txt 2>&1 &
for _ in $(seq 50); do
  dbus-send --system --print-reply --dest=org.freedesktop.DBus / org.freedesktop.DBus.NameHasOwner \
    string:org.freedesktop.PolicyKit1 2> /dev/null | grep -q true && break
  sleep 0.2
done
useradd -m essai
echo "  (polkitd prêt : $POLKITD ; compte « essai »)"

autoriser_essai() {
  # L'ancien polkit (Ubuntu 22.04) lit les .pkla ; le nouveau (Fedora), des règles JavaScript.
  mkdir -p /etc/polkit-1/localauthority/50-local.d /etc/polkit-1/rules.d
  printf '[essai]\nIdentity=unix-user:essai\nAction=org.freedesktop.policykit.exec\nResultAny=yes\nResultInactive=yes\nResultActive=yes\n' \
    > /etc/polkit-1/localauthority/50-local.d/essai.pkla
  cat > /etc/polkit-1/rules.d/50-essai.rules << 'REGLE'
polkit.addRule(function (action, subject) {
  if (action.id == "org.freedesktop.policykit.exec" && subject.user == "essai") {
    return polkit.Result.YES;
  }
});
REGLE
  # polkitd relit ses règles quand elles changent ; on lui laisse le temps.
  sleep 2
}

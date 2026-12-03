#!/bin/zsh
# Doppelklick im Finder: baut Tarnkappe, signiert mit Developer ID, lässt die App bei Apple
# notarisieren, heftet das Ticket an und prüft das Ergebnis.
# macOS fragt dabei ggf. nach dem Schlüsselbund: »Immer erlauben« oder »Erlauben« wählen.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"

PROFILE="${NOTARY_PROFILE:-token-monitor-notary}"
echo "Prüfe Notarisierungsprofil »$PROFILE« …"
if ! xcrun notarytool history --keychain-profile "$PROFILE" >/dev/null 2>&1; then
  echo
  echo "Das Profil »$PROFILE« fehlt oder ist ungültig. Jetzt einmalig anlegen:"
  echo "  Apple-ID, Team-ID F7ZC4PZ39V und ein App-spezifisches Passwort (appleid.apple.com → Anmeldung und Sicherheit)."
  echo
  read "PROFILE?Name für das neue Profil [tarnkappe-notary]: "
  PROFILE="${PROFILE:-tarnkappe-notary}"
  xcrun notarytool store-credentials "$PROFILE" --team-id F7ZC4PZ39V
fi

LOG="receipts/notarize-output.log"
NOTARY_PROFILE="$PROFILE" ./scripts/release-mac.sh 2>&1 | tee "$LOG"
echo
echo "Ergebnis-Prüfung:" | tee -a "$LOG"
xcrun stapler validate dist/Tarnkappe-*.dmg 2>&1 | tee -a "$LOG"
spctl -a -t exec -vv dist/Tarnkappe.app 2>&1 | tee -a "$LOG"
echo
echo "Fertig. Das notarisierte Paket liegt in dist/. Du kannst dieses Fenster schließen."
read -k1 "?Taste drücken zum Schließen …"

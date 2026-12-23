# Hinweise für Claude

## GitHub Actions kosten Geld (Jo, 2026-12-21)
- Das freie Kontingent ist privat begrenzt; macOS-Minuten zählen zehnfach, Windows doppelt.
- CI läuft nur bei Pull Requests (nur Linux) und beim Release; die Installer baut nur das Release.
- Commits bündeln: erst lokal testen (`npm run check`, `npm test`, `cargo test`), dann einmal pushen, nicht nach jedem kleinen Schritt.
- Kein Release ohne Jos Wort.

# WhisprFree

WhisprFree ist eine minimale, plattformübergreifende (macOS + Windows) Diktier-App, die mit Tauri entwickelt wurde. Sie erfasst Audio über einen globalen Shortcut, transkribiert es entweder mit einer lokalen whisper.cpp-Engine oder der Groq Cloud API und fügt das Ergebnis automatisch in die aktuell fokussierte Anwendung ein.

## Features

- **Lokale Transkription:** Verwendet whisper.cpp für privates, On-Device-Diktieren.
- **Cloud Transkription:** Unterstützt Groq für blitzschnelle Ergebnisse.
- **Globaler Shortcut:** Starten Sie die Aufnahme von überall aus.
- **Auto-Paste:** Der transkribierte Text wird direkt eingefügt.
- **Deutsches Interface:** Vollständig lokalisierte Benutzeroberfläche.

## Entwicklung

Dieses Projekt verwendet:
- [Tauri v2](https://tauri.app/)
- [Vite](https://vitejs.dev/)
- [Vanilla TypeScript](https://www.typescriptlang.org/)
- [Rust](https://www.rust-lang.org/)

### Setup

1. Installieren Sie die Abhängigkeiten:
   ```bash
   npm install
   ```

2. Starten Sie den Entwicklungsmodus:
   ```bash
   npm run tauri dev
   ```

3. Builden Sie die Anwendung:
   ```bash
   npm run tauri build
   ```


$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; 

npm run tauri dev
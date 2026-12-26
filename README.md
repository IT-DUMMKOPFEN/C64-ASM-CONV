<p align="center"><img src="logo.png" width="128" alt="C64-ASM-CONV"></p>

# C64-ASM-CONV

**Deutsch** · [English](#english)

C64-ASM-CONV übersetzt C64-Quelltexte zwischen **ACME**, **64tass** und **Kick Assembler**, in alle sechs Richtungen. Die App läuft unter Windows, Linux und macOS (Apple Silicon und Intel), auf Deutsch und Englisch.

Version 0.5 · Done by IT-DUMMKOPFEN · MIT-Lizenz

![Die App](docs/app.png)

## Funktionen
- **Übersetzen beim Tippen:** links die Quelle, rechts das Ergebnis, die passende Zeile ist markiert
- **Erkennung** des Assemblers beim Öffnen, Einfügen und Hineinziehen
- **Kommentare und Einrückung** bleiben erhalten
- **Eingebundene Dateien** (`!source`, `.include`, `#import`) werden mit übersetzt
- **Hinweise** zu jeder Stelle, die du ansehen solltest, mit Sprung zur Zeile
- **Prüfen:** Original und Übersetzung bauen und Byte für Byte vergleichen, ACME und 64tass sind eingebaut
- **Verlauf** der letzten 100 Übersetzungen
- **Tag und Nacht**, Anleitung in der App (`F1`)

## Was übersetzt wird
Befehle und illegale Opcodes, Adressbreiten, globale, lokale und namenlose Marken, Zonen und Blöcke, Konstanten und Variablen, Rechnungen, Bedingungen, Schleifen, Makros, KickAss-Pseudokommandos und Funktionen, Texte mit ihren Zeichensätzen, Daten, Tabellen, Ausrichtung, `pseudopc`/`.logical`, virtuelle Bereiche, 64tass-Sektionen, Binärdateien, `BasicUpstart2` und SID-Dateien aus `LoadSid`.

## Grenzen
Nicht übersetzt werden KickAss-Segmente, `.struct`, `.define`, `.disk`, `.file`, `LoadPicture`, `Hashtable` und Plugins, 64tass-Strukturen und längere Funktionen, eigene Zeichentabellen und der 65816. Solche Zeilen stehen als `TODO`-Kommentar im Ergebnis und unter „Zu tun“.

64tass-Ergebnisse immer mit `-C -a` assemblieren. Der ganze Befehl steht in der Kopfzeile.

## Wie getestet wurde
Original und Übersetzung mit den echten Assemblern gebaut (ACME 0.97, 64tass 1.59, Kick Assembler 5.25) und Byte für Byte verglichen:
- **ACME:** 94 Programme nach 64tass und nach KickAss, alle identisch.
- **64tass:** vier Bibliotheken aus Prog8 nach ACME und nach KickAss, alle identisch.
- **KickAss:** 10 der 12 Beispiele aus dem KickAss-Paket nach ACME und nach 64tass identisch. Die zwei übrigen rechnen Bilder mit `LoadPicture` um und erscheinen unter „Zu tun“.

## Download
Fertige Versionen gibt es unter **Releases**. Die macOS-App ist nicht signiert, deshalb einmal `xattr -cr /Applications/C64-ASM-CONV.app` im Terminal ausführen.

## Eigenes ACME oder 64tass (optional)
Beide sind eingebaut (ACME 0.97, 64tass 1.59), eine Installation ist nicht nötig. Wer sie auch im Terminal oder in einer anderen Version nutzen will, installiert sie so und wählt sie in der **Anleitung** oder unter **Einstellungen** aus. Homebrew gibt es auf https://brew.sh/, 64tass heißt dort `tass64`. Die App findet die Assembler an diesen Stellen selbst:

| System | Installieren | Pfade |
|---|---|---|
| macOS Silicon | `brew install acme tass64` | `/opt/homebrew/bin/acme`, `/opt/homebrew/bin/64tass` |
| macOS Intel | `brew install acme tass64` | `/usr/local/bin/acme`, `/usr/local/bin/64tass` |
| Mint, Ubuntu, Debian | `sudo apt install acme 64tass` | `/usr/bin/acme`, `/usr/bin/64tass` |
| Linux mit Homebrew | `brew install acme tass64` | `/home/linuxbrew/.linuxbrew/bin/acme`, `/home/linuxbrew/.linuxbrew/bin/64tass` |
| Windows 11 | ZIP von [ACME](https://sourceforge.net/projects/acme-crossass/files/win32/) und [64tass](https://sourceforge.net/projects/tass64/files/binaries/) entpacken | nach `C:\acme` und `C:\64tass` |

Andere Wege:
- **macOS:** ACME als [ZIP](https://sourceforge.net/projects/acme-crossass/files/macOS/) nach `~/acme` entpacken und `xattr -cr ~/acme` ausführen. Homebrew will ACME ab April 2027 nicht mehr anbieten. 64tass gibt es auch bei MacPorts: `sudo port install 64tass`.
- **Windows:** 64tass mit MSYS2: `pacman -S mingw-w64-ucrt-x86_64-64tass`.
- **Arch, Fedora:** `sudo pacman -S acme` (64tass im AUR), `sudo dnf install 64tass`.
- **Quelltext:** beide mit `make` bauen und nach `~/acme` und `~/64tass` legen.

## KickAss.jar einrichten
Nur für **Prüfen** mit KickAss nötig, Übersetzen geht ohne. Die App zeigt diese Anleitung beim ersten Start.
1. `KickAssembler.zip` von der offiziellen Seite laden: http://theweb.dk/KickAssembler/Main.html
2. Entpacken und in der App unter **Einstellungen** die `KickAss.jar` wählen oder sie ins Fenster ziehen.
3. Java 8 oder neuer installieren.

Kick Assembler ist kostenlos, aber nicht Open Source. Eine Erlaubnis zur Weitergabe ist uns nicht bekannt, deshalb ist die Datei nicht enthalten.

## Lizenzen
C64-ASM-CONV steht unter der MIT-Lizenz. Die mitgelieferten Programme **ACME** (Marco Baye) und **64tass** (Zsolt Kajtár) sind eigenständig und stehen unter der GPL-2.0-or-later. Quelltext und Lizenztexte liegen in [`vendor/`](vendor/).

## Selbst bauen
Voraussetzungen: Rust (stable), Node.js 20, unter Linux die Tauri-Abhängigkeiten (`libwebkit2gtk-4.1-dev` usw.).

```sh
npm install
tools/build_assemblers.sh   # ACME, 64tass (gcc, Windows: MinGW + Git Bash)
npm run tauri build
cargo test -p asmconv-core --release   # braucht acme und 64tass, mit KICKASS_JAR=… auch KickAss
```

Ohne Oberfläche: `cargo run --release -p asmconv-core --example conv acme tass spiel.asm ausgabe/`

ACME, 64tass und Kick Assembler gehören ihren Autoren (Marco Baye, Zsolt Kajtár, Mads Nielsen) und sind nicht enthalten.

---

## English

C64-ASM-CONV translates C64 sources between **ACME**, **64tass** and **Kick Assembler**, in all six directions. The app runs on Windows, Linux and macOS (Apple Silicon and Intel), in German and English.

### Features
- **Translates while you type:** source on the left, result on the right, the matching line is marked
- **Detects** the assembler when you open, paste or drop a source
- **Comments and indentation** are kept
- **Included files** (`!source`, `.include`, `#import`) are translated too
- **Notes** for every place you should look at, with a jump to the line
- **Check:** builds original and translation and compares every byte, ACME and 64tass are included
- **History** of the last 100 translations
- **Day and night**, manual inside the app (`F1`)

### What is translated
Instructions and illegal opcodes, address widths, global, local and anonymous labels, zones and blocks, constants and variables, calculations, conditions, loops, macros, KickAss pseudo commands and functions, texts with their character sets, data, tables, alignment, `pseudopc`/`.logical`, virtual areas, 64tass sections, binary files, `BasicUpstart2` and SID files from `LoadSid`.

### Limits
Not translated: KickAss segments, `.struct`, `.define`, `.disk`, `.file`, `LoadPicture`, `Hashtable` and plugins, 64tass structures and longer functions, custom character tables and the 65816. Such lines are in the result as `TODO` comments and listed under "To do".

Always assemble 64tass results with `-C -a`. The full command is in the header.

### How it was tested
Original and translation were built with the real assemblers (ACME 0.97, 64tass 1.59, Kick Assembler 5.25) and compared byte by byte:
- **ACME:** 94 programs to 64tass and to KickAss, all identical.
- **64tass:** four libraries from Prog8 to ACME and to KickAss, all identical.
- **KickAss:** 10 of the 12 examples in the KickAss package to ACME and to 64tass, identical. The other two convert pictures with `LoadPicture` and are listed under "To do".

### Download
Ready-made versions are under **Releases**. The macOS app is not signed, so run `xattr -cr /Applications/C64-ASM-CONV.app` once in the terminal.

### Your own ACME or 64tass (optional)
Both are included (ACME 0.97, 64tass 1.59), you do not have to install them. If you want them in the terminal too, or another version, install them like this and choose them in the **Manual** or under **Settings**. Homebrew is at https://brew.sh/ and calls 64tass `tass64`. The app finds the assemblers in these places by itself:

| System | Install | Paths |
|---|---|---|
| macOS Silicon | `brew install acme tass64` | `/opt/homebrew/bin/acme`, `/opt/homebrew/bin/64tass` |
| macOS Intel | `brew install acme tass64` | `/usr/local/bin/acme`, `/usr/local/bin/64tass` |
| Mint, Ubuntu, Debian | `sudo apt install acme 64tass` | `/usr/bin/acme`, `/usr/bin/64tass` |
| Linux with Homebrew | `brew install acme tass64` | `/home/linuxbrew/.linuxbrew/bin/acme`, `/home/linuxbrew/.linuxbrew/bin/64tass` |
| Windows 11 | unpack the ZIP of [ACME](https://sourceforge.net/projects/acme-crossass/files/win32/) and [64tass](https://sourceforge.net/projects/tass64/files/binaries/) | into `C:\acme` and `C:\64tass` |

Other ways:
- **macOS:** unpack ACME as a [ZIP](https://sourceforge.net/projects/acme-crossass/files/macOS/) to `~/acme` and run `xattr -cr ~/acme`. Homebrew plans to stop offering ACME from April 2027. MacPorts has 64tass too: `sudo port install 64tass`.
- **Windows:** 64tass with MSYS2: `pacman -S mingw-w64-ucrt-x86_64-64tass`.
- **Arch, Fedora:** `sudo pacman -S acme` (64tass in the AUR), `sudo dnf install 64tass`.
- **Source:** build both with `make` and put them into `~/acme` and `~/64tass`.

### Set up KickAss.jar
Only needed for **Check** with KickAss, translating works without it. The app shows this guide at the first start.
1. Get `KickAssembler.zip` from the official page: http://theweb.dk/KickAssembler/Main.html
2. Unpack it and choose `KickAss.jar` under **Settings** in the app, or drop it on the window.
3. Install Java 8 or newer.

Kick Assembler is free of charge but not open source. We know of no permission to pass it on, so the file is not included.

### Licences
C64-ASM-CONV is under the MIT licence. The included programs **ACME** (Marco Baye) and **64tass** (Zsolt Kajtár) are separate and under GPL-2.0-or-later. Source and licence texts are in [`vendor/`](vendor/).

### Build it yourself
You need Rust (stable), Node.js 20 and, on Linux, the Tauri dependencies (`libwebkit2gtk-4.1-dev` etc.).

```sh
npm install
tools/build_assemblers.sh   # ACME, 64tass (gcc, Windows: MinGW + Git Bash)
npm run tauri build
cargo test -p asmconv-core --release   # needs acme and 64tass, with KICKASS_JAR=… KickAss too
```

ACME, 64tass and Kick Assembler belong to their authors (Marco Baye, Zsolt Kajtár, Mads Nielsen) and are not included.

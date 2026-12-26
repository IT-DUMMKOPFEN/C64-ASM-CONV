// Texts in German and English
const TABLE = `
<tr><td><code>!byte 1,2</code></td><td><code>.byte 1,2</code></td><td><code>.byte 1,2</code></td></tr>
<tr><td><code>!scr "abc"</code></td><td><code>.enc "screen"</code> + <code>.text "abc"</code></td><td><code>.text "abc"</code></td></tr>
<tr><td><code>!pet "abc"</code></td><td><code>.enc "none"</code> + <code>.text "abc"</code></td><td><code>.encoding "petscii_mixed"</code> + <code>.text</code></td></tr>
<tr><td><code>!fill 8, 0</code></td><td><code>.fill 8, 0</code></td><td><code>.fill 8, 0</code></td></tr>
<tr><td><code>!align 255, 0</code></td><td><code>.align $100, $ea</code></td><td><code>.fill (0 - *) &amp; 255, $ea</code></td></tr>
<tr><td><code>!if a = 1 { } else { }</code></td><td><code>.if a == 1</code> … <code>.else</code> … <code>.endif</code></td><td><code>.if (a == 1) { } else { }</code></td></tr>
<tr><td><code>!for i, 0, 9 { }</code></td><td><code>.for i := 0, i &lt; 10, i += 1</code> … <code>.endfor</code></td><td><code>.for (var i = 0; i &lt; 10; i++) { }</code></td></tr>
<tr><td><code>!macro m .a { }</code>, <code>+m 1</code></td><td><code>m .macro a</code> … <code>.endmacro</code>, <code>#m 1</code></td><td><code>.macro m(a) { }</code>, <code>m(1)</code></td></tr>
<tr><td><code>!pseudopc $c000 { }</code></td><td><code>.logical $c000</code> … <code>.endlogical</code></td><td><code>.pseudopc $c000 { }</code></td></tr>
<tr><td><code>!binary "f", len, skip</code></td><td><code>.binary "f", skip, len</code></td><td><code>.import binary "f", skip, len</code></td></tr>
<tr><td><code>!source "x.asm"</code></td><td><code>.include "x.asm"</code></td><td><code>#import "x.asm"</code></td></tr>
<tr><td><code>lda+2 $20</code></td><td><code>lda @w $20</code></td><td><code>lda.abs $20</code></td></tr>
<tr><td><code>-</code> / <code>bne -</code></td><td><code>-</code> / <code>bne -</code></td><td><code>!:</code> / <code>bne !-</code></td></tr>
<tr><td><code>.loop</code>, <code>@loop</code></td><td><code>_loop</code></td><td><code>loop:</code></td></tr>`;

// Where to get KickAss.jar: shown at the first start and in the manual
const KICK_DE = `
<ol>
<li><b>Herunterladen:</b> Öffne die offizielle Seite <code>theweb.dk/KickAssembler</code> und lade dort <code>KickAssembler.zip</code>. <button class="small" data-page="kickass">Seite öffnen</button></li>
<li><b>Entpacken:</b> Entpacke die ZIP. Die Datei <code>KickAss.jar</code> liegt direkt darin.</li>
<li><b>Eintragen:</b> Klick auf <button class="small" data-kick="pick">KickAss.jar wählen …</button> oder zieh die <code>KickAss.jar</code> ins Fenster. Später geht das auch unter <b>Einstellungen</b>.</li>
<li><b>Java:</b> KickAss ist ein Java-Programm und braucht Java 8 oder neuer. <button class="small" data-page="java">Java holen</button></li>
</ol>
<p class="hint">Tipp: Liegt die Datei im Ordner <code>KickAssembler</code> in deinem Benutzerordner, findet die App sie von selbst.</p>
<div class="kick-state"></div>`;
const KICK_EN = `
<ol>
<li><b>Download:</b> open the official page <code>theweb.dk/KickAssembler</code> and get <code>KickAssembler.zip</code> there. <button class="small" data-page="kickass">Open page</button></li>
<li><b>Unpack:</b> unpack the ZIP. The file <code>KickAss.jar</code> is directly inside.</li>
<li><b>Set up:</b> click <button class="small" data-kick="pick">Choose KickAss.jar …</button> or drop <code>KickAss.jar</code> on the window. You can also do this later under <b>Settings</b>.</li>
<li><b>Java:</b> KickAss is a Java program and needs Java 8 or newer. <button class="small" data-page="java">Get Java</button></li>
</ol>
<p class="hint">Tip: if the file is in a folder called <code>KickAssembler</code> in your home folder, the app finds it by itself.</p>
<div class="kick-state"></div>`;

// How to install ACME and 64tass: {os} blocks, the own system is opened
const cmd = (s) => `<div class="cmd"><code>${s}</code><button class="small" data-copy="1">⧉</button></div>`;
const BREW = cmd('/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"');
const paths = (rows) => `<table class="paths">${rows.map(([a, b]) => `<tr><td>${a}</td><td>${b.map((x) => `<code>${x}</code>`).join("<br>")}</td></tr>`).join("")}</table>`;
const P_SILICON = ["/opt/homebrew/bin/acme", "/opt/homebrew/bin/64tass"];
const P_INTEL = ["/usr/local/bin/acme", "/usr/local/bin/64tass"];
const P_BREW = ["/home/linuxbrew/.linuxbrew/bin/acme", "/home/linuxbrew/.linuxbrew/bin/64tass"];
const P_LINUX = ["/usr/bin/acme", "/usr/bin/64tass"];
const P_WIN = ["C:\\acme\\…\\acme.exe", "C:\\64tass\\…\\64tass.exe"];
const ASM_DE = `
<details data-os="mac"><summary>macOS (Silicon und Intel) mit Homebrew</summary>
<ol>
<li><b>Homebrew holen</b>, falls es noch fehlt: Terminal öffnen, diese Zeile einfügen und den Anweisungen folgen. <button class="small" data-page="brew">brew.sh öffnen</button>${BREW}</li>
<li><b>Assembler installieren.</b> 64tass heißt bei Homebrew <code>tass64</code>:${cmd("brew install acme tass64")}</li>
<li>Meldet das Terminal <code>command not found: brew</code>, die Zeilen unter „Next steps“ ausführen, die Homebrew am Ende seiner Installation anzeigt.</li>
</ol>
<p><b>Pfade:</b></p>${paths([["Apple Silicon", P_SILICON], ["Intel", P_INTEL]])}
<p class="hint">Auf Intel-Macs baut Homebrew ACME aus dem Quelltext. Das braucht einmal <code>xcode-select --install</code>. Homebrew unterstützt Intel-Macs nur noch eingeschränkt.</p>
<p><b>Ohne Homebrew:</b></p>
<ul>
<li><b>ACME als ZIP:</b> im Benutzerordner in einen Ordner <code>acme</code> entpacken, dann einmal: <button class="small" data-page="acme-mac">Seite öffnen</button>${cmd("xattr -cr ~/acme")}Wichtig ab April 2027: Dann will Homebrew ACME nicht mehr anbieten.</li>
<li><b>64tass mit MacPorts:</b> landet in <code>/opt/local/bin/64tass</code>. <button class="small" data-page="ports">MacPorts öffnen</button>${cmd("sudo port install 64tass")}</li>
</ul>
</details>
<details data-os="win"><summary>Windows 11</summary>
<p>Homebrew gibt es nicht direkt für Windows, nur im Linux-Teil WSL. Programme von dort kann diese App nicht benutzen. Nimm die ZIP-Dateien:</p>
<ol>
<li><b>ACME:</b> die neueste Datei laden, zum Beispiel <code>acme0.97win.zip</code>. <button class="small" data-page="acme-win">Seite öffnen</button></li>
<li><b>64tass:</b> die neueste Datei laden, zum Beispiel <code>64tass-1.60.3243.zip</code>. <button class="small" data-page="tass-win">Seite öffnen</button></li>
<li><b>Entpacken:</b> Rechtsklick auf die ZIP, „Alle extrahieren …“, als Ziel <code>C:\\acme</code> und <code>C:\\64tass</code>.</li>
</ol>
<p><b>Pfade:</b></p>${paths([["Windows", P_WIN]])}
<p class="hint">Unterordner aus der ZIP stören nicht, die App sucht darin. An <code>PATH</code> musst du nichts ändern.</p>
<p><b>Andere Wege:</b></p>
<ul>
<li><b>Eigener Ordner:</b> Die Programme dürfen überall liegen. Dann <code>acme.exe</code> und <code>64tass.exe</code> unter <b>Einstellungen</b> wählen.</li>
<li><b>64tass mit MSYS2:</b> im Fenster „MSYS2 UCRT64“ eingeben, landet in <code>C:\\msys64\\ucrt64\\bin</code>. <button class="small" data-page="msys">MSYS2 öffnen</button>${cmd("pacman -S mingw-w64-ucrt-x86_64-64tass")}</li>
</ul>
</details>
<details data-os="linux"><summary>Linux</summary>
<p><b>Mint, Ubuntu, Debian</b> haben beide in der Paketverwaltung, Homebrew ist nicht nötig:</p>${cmd("sudo apt install acme 64tass")}
<p><b>Arch</b> hat ACME (<code>sudo pacman -S acme</code>), 64tass liegt im AUR. <b>Fedora</b> hat 64tass (<code>sudo dnf install 64tass</code>).</p>
<p><b>Alternative für alle:</b> Homebrew geht auch unter Linux. <button class="small" data-page="brew">brew.sh öffnen</button></p>${BREW}${cmd("brew install acme tass64")}
<p><b>Pfade:</b></p>${paths([["apt", P_LINUX], ["Homebrew", P_BREW]])}
</details>
<p><b>Für Bastler:</b> Beide sind Open Source und lassen sich unter macOS und Linux mit <code>make</code> bauen. Lege sie nach <code>~/acme</code> und <code>~/64tass</code>, dann findet die App sie. <button class="small" data-page="acme-src">ACME</button> <button class="small" data-page="tass-src">64tass</button></p>
<p>Danach unten auf <b>Neu suchen</b> klicken und den gefundenen Assembler wählen. Liegt er woanders, trag ihn unter <b>Einstellungen</b> ein. Ein leeres Feld nimmt den eingebauten. Im Terminal zeigt <code>which acme</code> den Pfad, unter Windows <code>where acme</code>, falls er im <code>PATH</code> steht.</p>
<div class="kick-state" data-kind="asm"></div>`;
const ASM_EN = `
<details data-os="mac"><summary>macOS (Silicon and Intel) with Homebrew</summary>
<ol>
<li><b>Get Homebrew</b> if you do not have it: open the Terminal, paste this line and follow the instructions. <button class="small" data-page="brew">Open brew.sh</button>${BREW}</li>
<li><b>Install the assemblers.</b> Homebrew calls 64tass <code>tass64</code>:${cmd("brew install acme tass64")}</li>
<li>If the Terminal says <code>command not found: brew</code>, run the lines under "Next steps" that Homebrew shows at the end of its installation.</li>
</ol>
<p><b>Paths:</b></p>${paths([["Apple Silicon", P_SILICON], ["Intel", P_INTEL]])}
<p class="hint">On Intel Macs Homebrew builds ACME from source. This needs <code>xcode-select --install</code> once. Homebrew supports Intel Macs only to a limited extent now.</p>
<p><b>Without Homebrew:</b></p>
<ul>
<li><b>ACME as a ZIP:</b> unpack it into a folder called <code>acme</code> in your home folder, then once: <button class="small" data-page="acme-mac">Open page</button>${cmd("xattr -cr ~/acme")}Important from April 2027, when Homebrew plans to stop offering ACME.</li>
<li><b>64tass with MacPorts:</b> ends up in <code>/opt/local/bin/64tass</code>. <button class="small" data-page="ports">Open MacPorts</button>${cmd("sudo port install 64tass")}</li>
</ul>
</details>
<details data-os="win"><summary>Windows 11</summary>
<p>There is no Homebrew for Windows itself, only inside the Linux part WSL. This app cannot use programs from there. Take the ZIP files:</p>
<ol>
<li><b>ACME:</b> get the newest file, for example <code>acme0.97win.zip</code>. <button class="small" data-page="acme-win">Open page</button></li>
<li><b>64tass:</b> get the newest file, for example <code>64tass-1.60.3243.zip</code>. <button class="small" data-page="tass-win">Open page</button></li>
<li><b>Unpack:</b> right-click the ZIP, "Extract All…", with <code>C:\\acme</code> and <code>C:\\64tass</code> as the destination.</li>
</ol>
<p><b>Paths:</b></p>${paths([["Windows", P_WIN]])}
<p class="hint">Folders inside the ZIP do not matter, the app looks into them. You do not have to change <code>PATH</code>.</p>
<p><b>Other ways:</b></p>
<ul>
<li><b>Your own folder:</b> the programs can be anywhere. Choose <code>acme.exe</code> and <code>64tass.exe</code> under <b>Settings</b> then.</li>
<li><b>64tass with MSYS2:</b> enter this in the "MSYS2 UCRT64" window, it ends up in <code>C:\\msys64\\ucrt64\\bin</code>. <button class="small" data-page="msys">Open MSYS2</button>${cmd("pacman -S mingw-w64-ucrt-x86_64-64tass")}</li>
</ul>
</details>
<details data-os="linux"><summary>Linux</summary>
<p><b>Mint, Ubuntu, Debian</b> have both in their package manager, Homebrew is not needed:</p>${cmd("sudo apt install acme 64tass")}
<p><b>Arch</b> has ACME (<code>sudo pacman -S acme</code>), 64tass is in the AUR. <b>Fedora</b> has 64tass (<code>sudo dnf install 64tass</code>).</p>
<p><b>Alternative for all:</b> Homebrew works on Linux too. <button class="small" data-page="brew">Open brew.sh</button></p>${BREW}${cmd("brew install acme tass64")}
<p><b>Paths:</b></p>${paths([["apt", P_LINUX], ["Homebrew", P_BREW]])}
</details>
<p><b>For tinkerers:</b> both are open source and can be built with <code>make</code> on macOS and Linux. Put them into <code>~/acme</code> and <code>~/64tass</code> and the app finds them. <button class="small" data-page="acme-src">ACME</button> <button class="small" data-page="tass-src">64tass</button></p>
<p>Then click <b>Search again</b> below and choose the assembler that was found. If it is somewhere else, enter it under <b>Settings</b>. An empty field uses the included one. <code>which acme</code> shows the path in a terminal, on Windows <code>where acme</code> if it is in the <code>PATH</code>.</p>
<div class="kick-state" data-kind="asm"></div>`;

const I18N = {
  de: {
    history: "Verlauf", settings: "Einstellungen", help: "Anleitung", info: "Info",
    day: "☀ Tag", night: "☾ Nacht",
    from: "Von", to: "Nach", detected: "erkannt",
    open: "Öffnen …", clear: "Neu", copy: "Kopieren", save: "Speichern …", verify: "Prüfen",
    empty_head: "Quelltext hierher ziehen oder einfügen", empty_text: "ACME, 64tass oder Kick Assembler. Die Sprache wird erkannt.",
    swap: "Ergebnis zurück übersetzen (Seiten tauschen)",
    notes: "Hinweise", error: "Zu tun", warn: "Prüfen", infol: "Info",
    no_notes: "Keine Hinweise. Alles wurde übersetzt.", no_source: "Hier stehen gleich die Hinweise zur Übersetzung.",
    lines: "{n} Zeilen", lines_all: "{n} Zeilen in {f} Dateien", unnamed: "ohne Namen",
    drop: "Datei loslassen",
    ready: "Bereit.", done: "Übersetzt in {ms} ms.", saved: "Gespeichert: {p}", copied: "Kopiert.", loaded: "Geöffnet: {p}",
    same: "Quelle und Ziel sind gleich. Bitte zwei verschiedene Assembler wählen.",
    exists: "Diese Dateien gibt es schon. Überschreiben?", overwrite: "Überschreiben", cancel: "Abbrechen", close: "Schließen",
    v_wait: "Assembliere beide Fassungen …",
    v_ok: "✓ Byte-identisch ({n} Bytes ab {a})", v_pad: "✓ Gleicher Inhalt ({n} Bytes ab {a}), nur leere Bytes am Rand",
    v_diff: "✗ {d} Bytes verschieden, zuerst bei {a}",
    v_missing: "{t} ist nicht eingerichtet", v_src: "Das Original lässt sich mit {t} nicht assemblieren", v_dst: "Die Übersetzung lässt sich mit {t} nicht assemblieren",
    v_setup: "Einrichten …", v_log: "Meldungen …",
    set_head: "Einstellungen", set_tools: "Assembler für „Prüfen“",
    set_hint: "ACME und 64tass sind eingebaut. Trag hier nur etwas ein, wenn du eigene nehmen willst. Kick Assembler braucht KickAss.jar und Java.",
    pick: "Wählen …", set_opts: "Übersetzung",
    opt_header: "Kopfzeile mit Assembler-Befehl einfügen", opt_follow: "Eingebundene Dateien mit übersetzen",
    opt_plain: "64tass-Quellen ohne <code>-a</code> lesen (Text als ASCII statt PETSCII)",
    hist_head: "Verlauf", hist_empty: "Noch keine Übersetzungen.", hist_hint: "Die letzten 100 Übersetzungen, nur auf diesem Computer gespeichert.",
    hist_open: "Öffnen", hist_del: "Löschen", hist_clear: "Verlauf leeren", hist_sure: "Wirklich alles löschen?", ok_checked: "byte-identisch", bad_checked: "Abweichung",
    n_todo: "{n} zu tun", n_warn: "{n} prüfen",
    a_ok: "ACME:", a_no: "ACME nicht gefunden", s_ok: "64tass:", s_no: "64tass nicht gefunden", built: "eingebaut", use_own: "{p} benutzen", use_built: "Eingebautes benutzen", rescan: "Neu suchen", inst: "Eigene installieren …", copied_cmd: "Befehl kopiert",
    k_ok: "KickAss.jar gefunden", k_no: "KickAss.jar noch nicht eingerichtet", j_ok: "Java gefunden", j_no: "Java nicht gefunden",
    k_saved: "KickAss.jar eingetragen: {p}", start: "Los geht’s",
    welcome_html: `
<h2>Willkommen bei C64-ASM-CONV</h2>
<p>Zum <b>Übersetzen</b> brauchst du nichts weiter: Quelltext links einfügen, Ziel wählen, fertig.</p>
<p>Der Knopf <b>Prüfen</b> assembliert Original und Übersetzung und vergleicht jedes Byte. <b>ACME und 64tass sind eingebaut</b>, das geht sofort.</p>
<p>Nur <b>Kick Assembler</b> ist aus Lizenzgründen nicht enthalten. Wenn du ihn beim Prüfen brauchst, richte ihn einmal ein:</p>
<h3>KickAss.jar einrichten</h3>${KICK_DE}
<p class="hint">Diese Anleitung findest du jederzeit unter <b>Anleitung</b>.</p>`,
    help_html: `
<h2>Anleitung</h2>
<h3>So geht es</h3>
<ol>
<li>Quelltext links einfügen, mit <b>Öffnen</b> laden oder die Datei ins Fenster ziehen. Der Assembler wird erkannt und lässt sich unter <b>Von</b> ändern.</li>
<li>Unter <b>Nach</b> das Ziel wählen. Die Übersetzung erscheint sofort und folgt jeder Änderung.</li>
<li>Unten die <b>Hinweise</b> ansehen. Ein Klick springt zur Zeile.</li>
<li><b>Speichern</b> oder <b>Kopieren</b>. Der passende Befehl zum Assemblieren steht unter dem Ergebnis.</li>
</ol>
<p>Mit <b>⇄</b> wird das Ergebnis zur neuen Quelle und zurück übersetzt.</p>
<h3>Prüfen</h3>
<p><b>Prüfen</b> assembliert Original und Übersetzung und vergleicht jedes Byte. <b>ACME 0.97</b> und <b>64tass 1.59</b> sind eingebaut, auch die ACME-Bibliothek (<code>!source &lt;cbm/…&gt;</code>). Nur <code>KickAss.jar</code> musst du selbst holen.</p>
<h3>KickAss.jar einrichten</h3>
<p>Nur nötig, wenn du KickAss-Quelltexte <b>prüfen</b> willst. Übersetzen geht ohne.</p>${KICK_DE}
<h3 id="own">Eigenes ACME oder 64tass benutzen</h3>
<p>Nicht nötig, beide sind eingebaut. Willst du sie auch im Terminal oder eine andere Version nehmen, installierst du sie so:</p>${ASM_DE}
<h3>Hinweise</h3>
<ul>
<li><b class="error">Zu tun</b>: Die Zeile konnte nicht übersetzt werden. Die Stelle ist im Ergebnis mit <code>TODO</code> markiert.</li>
<li><b class="warn">Prüfen</b>: Übersetzt, aber bitte ansehen.</li>
<li><b class="info">Info</b>: Etwas wurde anders gelöst als im Original.</li>
</ul>
<h3>Mehrere Dateien</h3>
<p>Mit <code>!source</code>, <code>.include</code> oder <code>#import</code> eingebundene Dateien werden mit übersetzt, wenn die Hauptdatei geöffnet (nicht eingefügt) wurde. Die neuen Dateien bekommen den Zusatz <code>_acme</code>, <code>_tass</code> oder <code>_kick</code>, deine Originale bleiben unverändert. Binärdateien werden nur verwiesen: Speichere das Ergebnis am besten in denselben Ordner.</p>
<h3>Was entspricht was?</h3>
<table><tr><th>ACME</th><th>64tass</th><th>Kick Assembler</th></tr>${TABLE}</table>
<h3>Gut zu wissen</h3>
<ul>
<li><b>64tass</b> immer mit <code>-C -a</code> aufrufen: <code>-C</code> unterscheidet Groß- und Kleinschreibung, <code>-a</code> wandelt Text in PETSCII.</li>
<li>Lokale Marken bekommen im Ziel eigene Namen, wenn sie dort sonst doppelt wären.</li>
<li>Namen, die im Ziel schon vergeben sind (etwa <code>x</code> in 64tass), bekommen einen Unterstrich.</li>
<li>Muss ein Befehl 16 Bit breit bleiben (<code>lda $0002</code> in ACME), wird das ausdrücklich hingeschrieben.</li>
<li>KickAss-Pseudokommandos und Funktionen gibt es in ACME nicht: Der Code oder das Ergebnis wird an jeder Stelle eingesetzt. SID-Dateien (<code>LoadSid</code>) werden gelesen und mit ihren Adressen eingetragen.</li>
</ul>
<h3>Grenzen</h3>
<p>Nicht übersetzt werden: KickAss-Segmente, <code>.struct</code>, <code>.define</code>, <code>.disk</code>, <code>.file</code>, <code>LoadPicture</code>, <code>Hashtable</code> und Plugins, 64tass-Strukturen und längere Funktionen, eigene Zeichentabellen und der 65816. Solche Stellen erscheinen immer unter „Zu tun“.</p>`,
    info_html: `<div class="about"><img src="logo.png" class="about-logo" alt=""><h2>C64-ASM-CONV</h2><p class="v">Version 0.5</p>
<p>Übersetzt C64-Quelltexte zwischen ACME, 64tass und Kick Assembler, in alle Richtungen.</p><p>Done by IT-DUMMKOPFEN<br>MIT-Lizenz</p>
<p><code>github.com/IT-DUMMKOPFEN/C64-ASM-CONV</code></p>
<h3>Versionen</h3><ul><li><b>0.5</b> (Dezember 2026): ACME und 64tass sind eingebaut, Prüfen geht ohne Installation. Eigene Versionen lassen sich weiter wählen. Die ACME-Bibliothek (<code>!source &lt;cbm/…&gt;</code>) wird mit übersetzt.</li><li><b>0.4</b> (Dezember 2026): Anleitung zum Installieren von ACME und 64tass für macOS, Windows und Linux, mit Homebrew und allen Pfaden. Die App findet die Assembler an mehr Stellen.</li><li><b>0.3</b> (Dezember 2026): Anleitung für KickAss.jar beim ersten Start, in der Hilfe und mit Erklärung in der Info. KickAss.jar lässt sich ins Fenster ziehen.</li><li><b>0.2</b> (Dezember 2026): mit dem echten Kick Assembler 5.25 geprüft und verbessert. KickAss-Pseudokommandos mit <code>getType()</code>, Namensräume, Koala-Bilder, Dateien in Unterordnern, 64tass-Blöcke nach KickAss.</li><li><b>0.1</b> (Dezember 2026): erste Version. Alle sechs Richtungen, eingebundene Dateien, Byte-Vergleich, Verlauf, Deutsch und Englisch, Tag und Nacht.</li></ul>
<h3>Die Assembler</h3><p>ACME von Marco Baye · 64tass von Zsolt Kajtár (soci) · Kick Assembler von Mads Nielsen</p><p><b>ACME 0.97</b> und <b>64tass 1.59</b> sind als eigene Programme eingebaut. Sie stehen unter der GNU GPL (Version 2 oder neuer), nicht unter der MIT-Lizenz dieser App. Die Lizenztexte liegen im Ordner <code>licenses</code> der App, der Quelltext im Ordner <code>vendor</code> auf GitHub.</p>
<h3>Warum ist KickAss.jar nicht dabei?</h3><p>Kick Assembler ist kostenlos, aber nicht Open Source. Die Rechte liegen bei Mads Nielsen, und eine Erlaubnis zur Weitergabe ist uns nicht bekannt. Deshalb lädt jeder die Datei selbst von der offiziellen Seite. Wie das geht, steht in der <b>Anleitung</b>. Deine mit KickAss erstellten Programme betrifft das nicht.</p></div>`,
  },
  en: {
    history: "History", settings: "Settings", help: "Manual", info: "Info",
    day: "☀ Day", night: "☾ Night",
    from: "From", to: "To", detected: "detected",
    open: "Open …", clear: "New", copy: "Copy", save: "Save …", verify: "Check",
    empty_head: "Drop or paste a source here", empty_text: "ACME, 64tass or Kick Assembler. The language is detected.",
    swap: "Translate the result back (swap sides)",
    notes: "Notes", error: "To do", warn: "Check", infol: "Info",
    no_notes: "No notes. Everything was translated.", no_source: "Notes about the translation appear here.",
    lines: "{n} lines", lines_all: "{n} lines in {f} files", unnamed: "unnamed",
    drop: "Drop the file",
    ready: "Ready.", done: "Translated in {ms} ms.", saved: "Saved: {p}", copied: "Copied.", loaded: "Opened: {p}",
    same: "Source and target are the same. Please choose two different assemblers.",
    exists: "These files exist already. Overwrite them?", overwrite: "Overwrite", cancel: "Cancel", close: "Close",
    v_wait: "Assembling both versions …",
    v_ok: "✓ Identical bytes ({n} bytes from {a})", v_pad: "✓ Same content ({n} bytes from {a}), only empty bytes at the edge",
    v_diff: "✗ {d} bytes differ, first at {a}",
    v_missing: "{t} is not set up", v_src: "{t} cannot assemble the original", v_dst: "{t} cannot assemble the translation",
    v_setup: "Set up …", v_log: "Messages …",
    set_head: "Settings", set_tools: "Assemblers for \"Check\"",
    set_hint: "ACME and 64tass are included. Only enter something here if you want to use your own. Kick Assembler needs KickAss.jar and Java.",
    pick: "Choose …", set_opts: "Translation",
    opt_header: "Add a header with the assembler command", opt_follow: "Translate included files too",
    opt_plain: "Read 64tass sources without <code>-a</code> (text is ASCII, not PETSCII)",
    hist_head: "History", hist_empty: "No translations yet.", hist_hint: "The last 100 translations, stored on this computer only.",
    hist_open: "Open", hist_del: "Delete", hist_clear: "Clear history", hist_sure: "Really delete everything?", ok_checked: "identical bytes", bad_checked: "difference",
    n_todo: "{n} to do", n_warn: "{n} to check",
    a_ok: "ACME:", a_no: "ACME not found", s_ok: "64tass:", s_no: "64tass not found", built: "included", use_own: "Use {p}", use_built: "Use the included one", rescan: "Search again", inst: "Install your own …", copied_cmd: "Command copied",
    k_ok: "KickAss.jar found", k_no: "KickAss.jar not set up yet", j_ok: "Java found", j_no: "Java not found",
    k_saved: "KickAss.jar set up: {p}", start: "Let's go",
    welcome_html: `
<h2>Welcome to C64-ASM-CONV</h2>
<p>You need nothing else to <b>translate</b>: paste a source on the left, choose the target, done.</p>
<p>The <b>Check</b> button assembles the original and the translation and compares every byte. <b>ACME and 64tass are included</b>, so this works at once.</p>
<p>Only <b>Kick Assembler</b> is not included, for licence reasons. If you need it for checking, set it up once:</p>
<h3>Set up KickAss.jar</h3>${KICK_EN}
<p class="hint">You can find this guide at any time under <b>Manual</b>.</p>`,
    help_html: `
<h2>Manual</h2>
<h3>How it works</h3>
<ol>
<li>Paste a source on the left, load it with <b>Open</b> or drop the file on the window. The assembler is detected and can be changed under <b>From</b>.</li>
<li>Choose the target under <b>To</b>. The translation appears at once and follows every change.</li>
<li>Look at the <b>Notes</b> below. A click jumps to the line.</li>
<li><b>Save</b> or <b>Copy</b>. The command that assembles the result is shown below it.</li>
</ol>
<p><b>⇄</b> makes the result the new source and translates it back.</p>
<h3>Check</h3>
<p><b>Check</b> assembles the original and the translation and compares every byte. <b>ACME 0.97</b> and <b>64tass 1.59</b> are included, with the ACME library (<code>!source &lt;cbm/…&gt;</code>). You only have to get <code>KickAss.jar</code> yourself.</p>
<h3>Set up KickAss.jar</h3>
<p>Only needed if you want to <b>check</b> KickAss sources. Translating works without it.</p>${KICK_EN}
<h3 id="own">Use your own ACME or 64tass</h3>
<p>Not necessary, both are included. If you want them in the terminal too, or another version, install them like this:</p>${ASM_EN}
<h3>Notes</h3>
<ul>
<li><b class="error">To do</b>: the line could not be translated. The place is marked <code>TODO</code> in the result.</li>
<li><b class="warn">Check</b>: translated, but please have a look.</li>
<li><b class="info">Info</b>: something was solved in a different way than in the original.</li>
</ul>
<h3>Several files</h3>
<p>Files included with <code>!source</code>, <code>.include</code> or <code>#import</code> are translated too if the main file was opened (not pasted). The new files get <code>_acme</code>, <code>_tass</code> or <code>_kick</code> added to their names, your originals stay as they are. Binary files are only referred to, so it is best to save the result in the same folder.</p>
<h3>What matches what?</h3>
<table><tr><th>ACME</th><th>64tass</th><th>Kick Assembler</th></tr>${TABLE}</table>
<h3>Good to know</h3>
<ul>
<li>Always call <b>64tass</b> with <code>-C -a</code>: <code>-C</code> makes names case-sensitive, <code>-a</code> converts text to PETSCII.</li>
<li>Local labels get names of their own if they would exist twice in the target.</li>
<li>Names that are taken in the target (such as <code>x</code> in 64tass) get an underscore.</li>
<li>If an instruction has to stay 16 bits wide (<code>lda $0002</code> in ACME), this is written down explicitly.</li>
<li>ACME has no pseudo commands or functions like KickAss: the code or the result is inserted at every place. SID files (<code>LoadSid</code>) are read and entered with their addresses.</li>
</ul>
<h3>Limits</h3>
<p>Not translated: KickAss segments, <code>.struct</code>, <code>.define</code>, <code>.disk</code>, <code>.file</code>, <code>LoadPicture</code>, <code>Hashtable</code> and plugins, 64tass structures and longer functions, custom character tables and the 65816. Such places always appear under "To do".</p>`,
    info_html: `<div class="about"><img src="logo.png" class="about-logo" alt=""><h2>C64-ASM-CONV</h2><p class="v">Version 0.5</p>
<p>Translates C64 sources between ACME, 64tass and Kick Assembler, in every direction.</p><p>Done by IT-DUMMKOPFEN<br>MIT License</p>
<p><code>github.com/IT-DUMMKOPFEN/C64-ASM-CONV</code></p>
<h3>Versions</h3><ul><li><b>0.5</b> (December 2026): ACME and 64tass are included, checking works without installing anything. Your own versions can still be chosen. The ACME library (<code>!source &lt;cbm/…&gt;</code>) is translated too.</li><li><b>0.4</b> (December 2026): guide for installing ACME and 64tass on macOS, Windows and Linux, with Homebrew and all paths. The app finds the assemblers in more places.</li><li><b>0.3</b> (December 2026): guide for KickAss.jar at the first start and in the manual, with the reason on the info page. KickAss.jar can be dropped on the window.</li><li><b>0.2</b> (December 2026): checked and improved with the real Kick Assembler 5.25. KickAss pseudo commands with <code>getType()</code>, namespaces, Koala pictures, files in subfolders, 64tass blocks to KickAss.</li><li><b>0.1</b> (December 2026): first version. All six directions, included files, byte comparison, history, German and English, day and night.</li></ul>
<h3>The assemblers</h3><p>ACME by Marco Baye · 64tass by Zsolt Kajtár (soci) · Kick Assembler by Mads Nielsen</p><p><b>ACME 0.97</b> and <b>64tass 1.59</b> are included as separate programs. They are under the GNU GPL (version 2 or later), not under the MIT licence of this app. The licence texts are in the <code>licenses</code> folder of the app, the source is in the <code>vendor</code> folder on GitHub.</p>
<h3>Why is KickAss.jar not included?</h3><p>Kick Assembler is free of charge but not open source. The rights belong to Mads Nielsen, and we know of no permission to pass it on. So everyone downloads the file from the official page. The <b>Manual</b> shows how. This does not affect the programs you make with KickAss.</p></div>`,
  },
};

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
    set_hint: "Nur für die Prüfung nötig. Leere Felder werden automatisch gesucht. Kick Assembler braucht zusätzlich Java.",
    pick: "Wählen …", set_opts: "Übersetzung",
    opt_header: "Kopfzeile mit Assembler-Befehl einfügen", opt_follow: "Eingebundene Dateien mit übersetzen",
    opt_plain: "64tass-Quellen ohne <code>-a</code> lesen (Text als ASCII statt PETSCII)",
    hist_head: "Verlauf", hist_empty: "Noch keine Übersetzungen.", hist_hint: "Die letzten 100 Übersetzungen, nur auf diesem Computer gespeichert.",
    hist_open: "Öffnen", hist_del: "Löschen", hist_clear: "Verlauf leeren", hist_sure: "Wirklich alles löschen?", ok_checked: "byte-identisch", bad_checked: "Abweichung",
    n_todo: "{n} zu tun", n_warn: "{n} prüfen",
    k_ok: "KickAss.jar gefunden", k_no: "KickAss.jar noch nicht eingerichtet", j_ok: "Java gefunden", j_no: "Java nicht gefunden",
    k_saved: "KickAss.jar eingetragen: {p}", start: "Los geht’s",
    welcome_html: `
<h2>Willkommen bei C64-ASM-CONV</h2>
<p>Zum <b>Übersetzen</b> brauchst du nichts weiter: Quelltext links einfügen, Ziel wählen, fertig.</p>
<p>Nur der Knopf <b>Prüfen</b> nutzt die Assembler auf deinem Computer. ACME und 64tass sucht die App selbst. <b>Kick Assembler</b> ist aus Lizenzgründen nicht enthalten und wird einmal eingerichtet:</p>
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
<p><b>Prüfen</b> assembliert Original und Übersetzung mit den Assemblern auf deinem Computer und vergleicht jedes Byte. Unter <b>Einstellungen</b> trägst du ein, wo <code>acme</code>, <code>64tass</code> und <code>KickAss.jar</code> liegen.</p>
<h3>KickAss.jar einrichten</h3>
<p>Nur nötig, wenn du KickAss-Quelltexte <b>prüfen</b> willst. Übersetzen geht ohne.</p>${KICK_DE}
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
    info_html: `<div class="about"><img src="logo.png" class="about-logo" alt=""><h2>C64-ASM-CONV</h2><p class="v">Version 0.3</p>
<p>Übersetzt C64-Quelltexte zwischen ACME, 64tass und Kick Assembler, in alle Richtungen.</p><p>Done by IT-DUMMKOPFEN<br>MIT-Lizenz</p>
<p><code>github.com/IT-DUMMKOPFEN/C64-ASM-CONV</code></p>
<h3>Versionen</h3><ul><li><b>0.3</b> (Dezember 2026): Anleitung für KickAss.jar beim ersten Start, in der Hilfe und mit Erklärung in der Info. KickAss.jar lässt sich ins Fenster ziehen.</li><li><b>0.2</b> (Dezember 2026): mit dem echten Kick Assembler 5.25 geprüft und verbessert. KickAss-Pseudokommandos mit <code>getType()</code>, Namensräume, Koala-Bilder, Dateien in Unterordnern, 64tass-Blöcke nach KickAss.</li><li><b>0.1</b> (Dezember 2026): erste Version. Alle sechs Richtungen, eingebundene Dateien, Byte-Vergleich, Verlauf, Deutsch und Englisch, Tag und Nacht.</li></ul>
<h3>Die Assembler</h3><p>ACME von Marco Baye · 64tass von Zsolt Kajtár (soci) · Kick Assembler von Mads Nielsen<br>Sie sind nicht enthalten und gehören ihren Autoren.</p>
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
    set_hint: "Only needed for checking. Empty fields are searched automatically. Kick Assembler also needs Java.",
    pick: "Choose …", set_opts: "Translation",
    opt_header: "Add a header with the assembler command", opt_follow: "Translate included files too",
    opt_plain: "Read 64tass sources without <code>-a</code> (text is ASCII, not PETSCII)",
    hist_head: "History", hist_empty: "No translations yet.", hist_hint: "The last 100 translations, stored on this computer only.",
    hist_open: "Open", hist_del: "Delete", hist_clear: "Clear history", hist_sure: "Really delete everything?", ok_checked: "identical bytes", bad_checked: "difference",
    n_todo: "{n} to do", n_warn: "{n} to check",
    k_ok: "KickAss.jar found", k_no: "KickAss.jar not set up yet", j_ok: "Java found", j_no: "Java not found",
    k_saved: "KickAss.jar set up: {p}", start: "Let's go",
    welcome_html: `
<h2>Welcome to C64-ASM-CONV</h2>
<p>You need nothing else to <b>translate</b>: paste a source on the left, choose the target, done.</p>
<p>Only the <b>Check</b> button uses the assemblers on your computer. The app looks for ACME and 64tass by itself. <b>Kick Assembler</b> is not included for licence reasons and is set up once:</p>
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
<p><b>Check</b> assembles the original and the translation with the assemblers on your computer and compares every byte. Under <b>Settings</b> you enter where <code>acme</code>, <code>64tass</code> and <code>KickAss.jar</code> are.</p>
<h3>Set up KickAss.jar</h3>
<p>Only needed if you want to <b>check</b> KickAss sources. Translating works without it.</p>${KICK_EN}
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
    info_html: `<div class="about"><img src="logo.png" class="about-logo" alt=""><h2>C64-ASM-CONV</h2><p class="v">Version 0.3</p>
<p>Translates C64 sources between ACME, 64tass and Kick Assembler, in every direction.</p><p>Done by IT-DUMMKOPFEN<br>MIT License</p>
<p><code>github.com/IT-DUMMKOPFEN/C64-ASM-CONV</code></p>
<h3>Versions</h3><ul><li><b>0.3</b> (December 2026): guide for KickAss.jar at the first start and in the manual, with the reason on the info page. KickAss.jar can be dropped on the window.</li><li><b>0.2</b> (December 2026): checked and improved with the real Kick Assembler 5.25. KickAss pseudo commands with <code>getType()</code>, namespaces, Koala pictures, files in subfolders, 64tass blocks to KickAss.</li><li><b>0.1</b> (December 2026): first version. All six directions, included files, byte comparison, history, German and English, day and night.</li></ul>
<h3>The assemblers</h3><p>ACME by Marco Baye · 64tass by Zsolt Kajtár (soci) · Kick Assembler by Mads Nielsen<br>They are not included and belong to their authors.</p>
<h3>Why is KickAss.jar not included?</h3><p>Kick Assembler is free of charge but not open source. The rights belong to Mads Nielsen, and we know of no permission to pass it on. So everyone downloads the file from the official page. The <b>Manual</b> shows how. This does not affect the programs you make with KickAss.</p></div>`,
  },
};

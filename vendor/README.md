# Mitgelieferte Assembler / Included assemblers

Unveränderte Quelltexte. `tools/build_assemblers.sh` baut daraus die Programme, die C64-ASM-CONV für **Prüfen** mitbringt.
Unmodified sources. `tools/build_assemblers.sh` builds the programs that C64-ASM-CONV brings along for **Check**.

| | Version | Autor / Author | Lizenz / License | Projekt / Project |
|---|---|---|---|---|
| ACME | 0.97 (SVN 2021-11-15) | Marco Baye | GPL-2.0-or-later, `acme/docs/COPYING` | https://sourceforge.net/projects/acme-crossass/ |
| 64tass | 1.59.3120 | Zsolt Kajtár (soci) | GPL-2.0-or-later, Teile / parts LGPL and MIT, `64tass/LICENSE-*` | https://sourceforge.net/projects/tass64/ |

Herkunft / Origin: Ubuntu 24.04 source packages (`apt source acme 64tass`), SHA-256:
```
51daafabec834428da6771d847df1f159f68467e7c2496340dd3a06b238e1635  acme_0.97~svn20211115+ds.orig.tar.xz
f33aaf77f44f9143a8afd2c2038e313a21afb8bbcf019b04675455f6649956ed  64tass_1.59.3120.orig.tar.xz
```
Weggelassen / Left out: ACME `contrib`, `examples`, `testing`; 64tass `amigaos4`, `examples`, `syntax`.

Beide sind eigenständige Programme und behalten ihre Lizenz. C64-ASM-CONV selbst steht unter MIT.
Both are separate programs and keep their licences. C64-ASM-CONV itself is under the MIT licence.

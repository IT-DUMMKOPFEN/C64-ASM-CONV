#importonce
.macro setBorder(c) {
        lda #c
        sta $d020
loop:   dex
        bne loop
}
.pseudocommand mov src : tar {
        lda src
        sta tar
}

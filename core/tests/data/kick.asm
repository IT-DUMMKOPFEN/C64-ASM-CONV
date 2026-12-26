// Kick feature test
/* block
   comment */
#define FLAG
#import "k1_lib.asm"
.const SCREEN = $0400
.var music = LoadSid("test.sid")
.label later = $d020
BasicUpstart2(start)
start:  sei
        lda #music.startSong-1
        jsr music.init
        :setBorder(RED)
        setBorder(later & 15)
        ldx #0
!loop:  lda text,x
        beq !+
        sta SCREEN,x
        inx
        bne !loop-
!:      lda #<irq
        sta $0314
        lda #>irq
        sta $0315
        mov #1 : $d021
        mov tab,x : SCREEN+40
        mov tab,x : zp
        inc smc + 1
smc:    lda #0
        lda val:#$10
        inc val
        lda.abs zp
        lda (zp),y
        jmp (vec)
        jsr sub
        jsr sub.inner
        rts
.label zp = $fb
irq:    {
        dec $d019
loop:   dex
        bne loop
        jsr music.play
        jmp $ea31
}
sub: {
loop:   dey
        bne loop
inner:  rts
}
vec:    .word start, irq
text:   .text "hello WORLD"
        .byte 0
.encoding "petscii_upper"
        .text "HELLO 123"
.encoding "petscii_mixed"
        .text "abc"
.encoding "screencode_mixed"
.align $10
tab:    .fill 16, 127.5+127.5*sin(toRadians(i*360/16))
        .fill 8, i*2
        .fill 4, $20
        .fillword 4, $0400+i*40
row:    .lohifill 25, SCREEN+i*40
        lda row.lo,x
        lda row.hi,x
        .fill 4, [1,2]
        .fill 8, round(100*cos(i*2*PI/8))
.for (var i=0; i<4; i++) {
        .byte i*64, i/2
        lda SCREEN+i*40
lab:    bne lab
}
.for (var y=8; y>0; y-=2) .byte y
.var x = 3
.while (x > 0) {
        .byte x
        .eval x--
}
.if (SCREEN == $0400 && x < 1) { .byte 1 } else { .byte 2 }
.if (x == 5) .byte 5
else .byte 6
#if FLAG
        .byte 7
#else
        .byte 8
#endif
#if !NOPE
        .byte 9
#endif
.enum { IDLE, RUN=5, JUMP }
        .byte IDLE, RUN, JUMP, x == 0 ? 10 : 20
.function f(a) { .return a*2+1 }
.function g(m) {
    .var r = 0
    .if (m > 2) .eval r = 1
    .for (var k=0; k<m; k++) { .eval r += k }
    .return r
}
        .byte f(5), g(4), g(1), 5/2*2, $ff & ~3, mod(7,3), pow(2,3), 300, -1
        .byte max(3,4), min(3,4), floor(7/2), <SCREEN+1, >SCREEN
        .import binary "data.bin", 2, 4
        .import c64 "data.bin", 1, 2
.pseudopc $c000 {
hi:     jmp hi
}
.var list = List().add(3,1,4)
        .byte list.get(1), list.size()
.namespace ns {
.label k = $77
foo:    lda #k
}
        jsr ns.foo
        lda #ns.k
        lax zp; axs #3; ahx $1234,y
        .print "done " + toHexString(*)
        .errorif * > $4000, "too long"
        .text "n=" + 5
        .text toIntString(1234)
        lda #'a'
        lda SCREEN+(3*40),x
        lda [1+2]*3
*=$0400 "Screen" virtual
buf:    .fill 40, 0
buf2:   .byte 0
*=$1000 "Music"
        .fill music.size, music.getData(i)
*=$1100
        sta buf2

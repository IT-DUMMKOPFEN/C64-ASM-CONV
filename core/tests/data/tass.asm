; feature test
        *= $0801
        .word (+), 2026
        .null $9e, format("%4d", start)
+       .word 0
screen  = $0400
COLS = 40
zp      = $fb
start   lda #<msg
        ldy #>msg
        jsr print
        jsr sub.init
        lda sub.val
        #copy16 $1234, zp
        #copy16 $5678
        .copy16 1,2
        #wait 3
        #mov #5, $d020
        lda later
        sta @w zp
_loop   dex
        bne _loop
        lsr a
        asl
        rts
later = $20
print   .proc
        sta zp
        sty zp+1
        ldy #0
-       lda (zp),y
        beq +
        sta screen,y
        iny
        bne -
+       rts
        .pend
unused  .proc
        nop
        .pend
sub     .block
init    lda #0
_x      sta val
        rts
val     .byte 0
        .bend
copy16  .macro v, t=$fd
        lda #<\v
        sta \t
        lda #>\v
        sta \t+1
        .endm
wait    .macro
        ldx #\1
_w      dex
        bne _w
        .endm
mov     .macro src, dst
        lda \src
        sta \dst
        .endm
double  .function a, b=2
        .endf a*b
        .enc "screen"
msg     .text "Hello World! @[]", 0
        .enc "none"
        .text "abc", "XYZ", $ff
        .ptext "len"
        .shift "end"
        .byte double(4), double(5,3), 'a', "b", 7/2, -7/2+10, -7%4, 2**4, %1010, $ff^$0f
        .word >$1234, <>$12345, start-1
        .rta start
        .long $123456
        .dword $12345678
        .fill 5, $ea
        .fill 3
        .align 16
tab     .for i = 0, i < 8, i += 1
        .byte i*16
        .next
        .for i in range(4)
        .byte round(127.5+127.5*sin(rad(i*90.0)))
        .next
        .bfor i = 0, i < 2, i += 1
        lda screen+i*COLS
        bne skip
        inc screen+i*COLS
skip    nop
        .next
        .rept 3
        .byte 1
        .next
cnt     := 0
        .while cnt < 3
        .byte cnt
cnt     += 1
        .endwhile
        .if COLS == 40 && zp > 5
        .byte 40
        .elsif COLS == 80
        .byte 80
        .else
        .byte 0
        .fi
        .switch COLS
        .case 40, 41
        .byte 1
        .default
        .byte 2
        .endswitch
        .cerror * > $2000, "too long ", *
        .logical $c000
high    jmp high
        lda #COLS > 20 ? 1 : 2
        .here
        .virtual $0200
buf     .fill 16
ptr     .word ?
        .endv
        sta buf
        lda ptr+1
        .byte <(1,2,3), [4,5]
        .weak
DEBUG = 0
        .endweak
        .if DEBUG
        brk
        .endif

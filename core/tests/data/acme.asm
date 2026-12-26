!cpu 6510
!to "x.prg", cbm
* = $0801
!byte $0b,$08,$0a,$00,$9e
!byte $30+entry/1000, $30+entry%1000/100, $30+entry%100/10, $30+entry%10, 0,0,0
!macro set16 .v, ~.last {
	lda #<.v
	sta zp
	lda #>.v
	sta zp+1
	!set .last = .v
}
!macro dly .n {
	ldx #.n
.l	dex
	bne .l
}
!macro dly .n, .m {
	ldx #.n
	ldy #.m
}
!addr zp = $fb
!addr { io1 = $d020
io2 = $d021 }
entry	lda #0 : sta io1 : sta io2
	+set16 $1234, ~l1
	!byte <l1
	+dly 5
	+dly 6,7
	lda late
	lda late+1,x
	ldx late,y
late = $30
	lda late
!zone irq {
.a	dec $d019
	bne .a
	jmp .b
.b	rts
}
!zone main
.a	dex
	bne .a
@c	inx
	beq @c
--	iny
-	dey
	bne -
	bne --
	beq ++
	beq +
+	nop
++	rts
txt !pet "Hallo Welt_^",13,0
 !scr "Hallo @[]_^", 0
 !text "raw Äb\n\"q\"\\", 0
 !raw "x"
 !ct scr
 !text "abc"
 lda #'a'
 !ct pet { !tx "abc" }
 !ct raw
 lda #'A'
 !scrxor $80, "inv"
!ifdef foo { !byte 1 } else { !byte 2 }
!ifndef DBG { DBG = 0 }
!if DBG { brk }
!if (zp = $fb) & (late > 5) { !byte 3 }
!if zp & 1 { !byte 4 }
!for i, 3 { !byte i }
!for i, 5, 1 { !byte i*3 }
!for i in [9,8] { !byte i }
!set k = 0
!do while k < 3 { !byte k
 !set k = k + 1 }
!while k > 0 { !set k = k - 1
 !byte k }
 !byte 7/2*2, 7%4, 2^5, 5 XOR 1, !5 & $ff, 1<<4, 256>>3, (5>3)*4, -3
 !byte int(3.9), int(sin(0.5)*100), 100*sin(0.5), len([1,2]), 5 DIV 2, 10/4*3, float(10)/4*3
 !word txt, txt-1, -2, 1=1
 !24 $123456
 !32 $12345678
 !be16 $1234
 !be24 $123456
 !be32 $12345678
 !hex 01 02ff
 !fill 3, $aa
 !fill 2
 !skip 2
 !align 15, 0
 !align 7, 3, 0
 lda $0005 : lda $05 : lda+1 $05 : lda+2 $05,x : lda ($05),y : lda ($05,x) : jmp ($1234)
 lda (3+4)*2,x
 slo $20 : anc #1 : asr #2 : sbx #3 : lxa #0 : ane #1 : jam : dop #1 : top $1234 : sha $1234,y : las $1234,y : isc $20,x
 lsr : asl : rol $1234
!pseudopc $c000 {
hi	jmp hi
	lda hi,x
}
!pseudopc $10 {
zl	lda zl
	lda zl2
zl2	nop
}
	jsr hi
	lda zl
 !if * > $2000 { !error "too long: ", * }
 !bin "data.bin", 4, 2
 !bin "data.bin",,30
 bcc *+4
 *=$0b00
 !byte %.#.#..#., %1010, 0x1f, &17

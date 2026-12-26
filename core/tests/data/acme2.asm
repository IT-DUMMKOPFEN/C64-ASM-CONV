* = $1000
MODE = 2
 jmp early
!if MODE = 1 {
early: lda #1
 V = 5
} else if MODE = 2 {
early: lda #2
 V = 6
} else {
early: lda #3
 V = 7
}
 !byte V, W
!if MODE > 1 { W = 8 } else { W = 9 }
BLACK = 7
 !byte BLACK
nop2: !pet "aZ_^", '^'
 !byte 5 & 3 = 3

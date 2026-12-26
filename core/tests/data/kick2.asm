// pseudo commands that look at their arguments, namespaces, functions
.function next16(arg) {
        .if (arg.getType() == AT_IMMEDIATE) .return CmdArgument(arg.getType(), >arg.getValue())
        .return CmdArgument(arg.getType(), arg.getValue() + 1)
}
.pseudocommand mov16 src : tar {
        lda src
        sta tar
        lda next16(src)
        sta next16(tar)
}
.pseudocommand irqEnd line : addr {
        .if (line.getType() != AT_NONE) { lda line; sta $d012 }
        .if (addr.getType() != AT_NONE) mov16 addr : $fffe
        rti
}
.function wave(n) { .return n * 2 }
.enum { A, B = 5, C }
BasicUpstart2(start)
* = $4000 "Main"
start:  mov16 #irq : $0314
        mov16 table,x : $20
        lda #start
        irqEnd #$32
irq:    irqEnd #$40 : #start
wave:   .fill 3, [i, wave(i), A]
        .byte B, C
table:  .word start, irq
.encoding "screencode_upper"
        .text "ABC abc_"

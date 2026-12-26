	!cpu 6510
	* = $0801
	!source "acme_lib.asm"
	!source "acme_lib.asm"
	lda #lib_red
	sta lib_color
	lda #lib_blue
	rts

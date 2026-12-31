; HW LAB's words and sound steps. Included by hwlab.s.

; One entry a step: the waveform, SG0's time constant and level, SG1's, SG2's, whether the DAC
; plays a square wave, how long (52 ms units), SGC, and the name.
sound_steps:
        .db 2, 1, 100, 31, 0, 0, 0, 0, 0, 0, 0, 30, $81, "SG0 N=356 SINE", 0
        .db 2, 0, 40, 31, 0, 0, 0, 0, 0, 0, 0, 30, $81, "SG0 N=40", 0
        .db 2, 0, 20, 31, 0, 0, 0, 0, 0, 0, 0, 30, $81, "SG0 N=20", 0
        .db 2, 0, 1, 31, 0, 0, 0, 0, 0, 0, 0, 20, $81, "SG0 N=1", 0
        .db 2, 0, 0, 31, 0, 0, 0, 0, 0, 0, 0, 20, $81, "SG0 N=0", 0
        .db 0, 0, 157, 31, 0, 0, 0, 0, 0, 0, 0, 20, $81, "SQUARE N=157 LEVEL 31", 0
        .db 0, 0, 157, 16, 0, 0, 0, 0, 0, 0, 0, 20, $81, "SQUARE N=157 LEVEL 16", 0
        .db 0, 0, 157, 8, 0, 0, 0, 0, 0, 0, 0, 20, $81, "SQUARE N=157 LEVEL 8", 0
        .db 0, 0, 157, 4, 0, 0, 0, 0, 0, 0, 0, 20, $81, "SQUARE N=157 LEVEL 4", 0
        .db 0, 0, 157, 1, 0, 0, 0, 0, 0, 0, 0, 20, $81, "SQUARE N=157 LEVEL 1", 0
        .db 0, 0, 0, 0, 0, 157, 31, 0, 0, 0, 0, 20, $82, "SG1 SQUARE N=157 LEVEL 31", 0
        .db 0, 0, 157, 31, 0, 157, 31, 0, 0, 0, 0, 30, $83, "SG0+SG1 SQUARE, BOTH 31", 0
        .db 1, 0, 157, 31, 0, 0, 0, 0, 0, 0, 0, 30, $81, "RAMP WAVE 0 TO F", 0
        .db 2, 0, 0, 0, 0, 0, 0, 15, 255, 31, 0, 160, $84, "NOISE N=4095", 0
        .db 2, 0, 0, 0, 0, 0, 0, 1, 100, 31, 0, 30, $84, "NOISE N=356", 0
        .db 2, 0, 0, 0, 0, 0, 0, 0, 20, 31, 0, 30, $84, "NOISE N=20", 0
        .db 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 30, $88, "DAC SQUARE, SGC=88", 0
        .db 0, 0, 157, 0, 0, 0, 0, 0, 0, 0, 1, 30, $89, "DAC, SGC=89, SG0 LEVEL 0", 0
        .db 0, 0, 157, 31, 0, 0, 0, 0, 0, 0, 1, 30, $89, "DAC, SGC=89, SG0 LEVEL 31", 0
        .db 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 20, $80, "DAC, SGC=80", 0
SOUND_STEPS = 20
waves:                          ; 32 signed samples each, low nibble first
        .db $77, $77, $77, $77, $77, $77, $77, $77, $88, $88, $88, $88, $88, $88, $88, $88
        .db $10, $32, $54, $76, $98, $BA, $DC, $FE, $10, $32, $54, $76, $98, $BA, $DC, $FE
        .db $10, $43, $65, $76, $77, $66, $45, $13, $F0, $CD, $AB, $9A, $99, $AA, $CB, $FD

s_menu: .db "GAME.COM HW LAB V1\n\n\n"
        .db "  RUN SAFE TESTS, 4 MINUTES\n"
        .db "  RUN RISKY TESTS\n"
        .db "  TOUCH: TAP THE CROSSES\n"
        .db "  RESULTS\n"
        .db "  REGISTERS AT LAUNCH\n"
        .db "  BUTTONS AND TOUCH, LIVE\n"
        .db "  SOUND: RECORD IT\n"
        .db "  SCREEN: FILM IT\n"
        .db "  LINK PORT PINS\n"
        .db "  CLEAR RESULTS\n"
        .db "  POWER OFF\n\n\n"
        .db "A CHOOSE   B LEAVE, STOP\n\n"
        .db "CLOCK SECONDS", 0
s_risky: .db "THE RISKY TESTS CHANGE LCD\nTIMING AND RUN OPCODES NOBODY\nHAS DOCUMENTED. ONE MAY HANG\nTHE CONSOLE.\n\n"
        .db "IF IT DOES: SWITCH OFF AND ON,\nKEEP THE DATA IF ASKED (A),\nLAUNCH AGAIN, AND RUN THEM\nAGAIN. IT GOES ON FROM THE\nNEXT ONE.\n\n"
        .db "A RUN   B LEAVE", 0
s_page: .db " RESULTS PAGE ", 0
s_sum:  .db " L/R PAGE  B LEAVE     SUM ", 0
s_none: .db "------", 0
s_hung: .db "HUNG", 0
s_tap:  .db "TAP THE CROSS\n\nB SKIPS IT", 0
s_regs: .db "REGISTERS AT LAUNCH\n", 0
s_input: .db "BUTTONS AND TOUCH, LIVE\n\n"
        .db "                   P0  P1\n"
        .db "PAD, UDLRMPSA BC\n"
        .db "POWER D\n\n"
        .db "TOUCH COL ROW HITS\n\n"
        .db "P3\n\n"
        .db "CLKT\n\n\n"
        .db "MENU LEAVES", 0
s_sound: .db "RECORD THIS, ABOUT 40 SECONDS.\n\nVOLUME FULL, MICROPHONE AT THE\nSPEAKER OR A LEAD FROM THE\nHEADPHONE SOCKET.\n\n"
        .db "A START   B LEAVE", 0
s_lcd:  .db "SCREEN   A NEXT   B LEAVE", 0
s_lcdc: .db "LCDC ", 0
s_blink: .db "LIGHT, DARK: FILM IT SLOWED", 0
s_flip: .db "EVERY VBLANK: GREY OR FLICKER?", 0
s_off:  .db "LCD OFF: LIGHT OR DARK?", 0
s_link: .db "LINK PORT   A NEXT   B LEAVE\n\nMEASURE EACH PAD TO GROUND.\nTHE LINE UNDER TEST:\n\n\n\nP3 READS", 0
s_blank: .db "                              ", 0
s_idle: .db "ALL HIGH (NOTHING SENT)", 0
s_dtr:  .db "P3.0 DTR LOW", 0
s_rts:  .db "P3.1 RTS LOW", 0
s_slow: .db "TXD SLOW, 00: 9 BITS LOW, 1 HI", 0
s_fast: .db "TXD FAST, 55: A SQUARE WAVE", 0

font:   .incbin "font.bin"      ; characters 32-95, 12 bytes each, drawn by gc_studio::font

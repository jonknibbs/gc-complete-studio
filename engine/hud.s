; The HUD (phase 27; docs/engine.md, HUD): text and numbers kept on the screen by the engine,
; each drawn again when its value changes, with no script. In the text bank, after the
; printed text, whose font and drawing it shares; the engine reaches it through tx_hud_set
; (scene_start), tx_hud_pre (each page, before anything is drawn) and tx_print_draw (each
; page, after the actors).
;
; In a band (HUD_TOP, HUD_BOTTOM) the world is drawn only in the rest of the screen (the
; view: view_y0, view_h, which bg_blit, the actors' cutting and the camera keep to), so the
; band is drawn only when something in it changes: its paper by the CPU, its elements as
; opaque blits that cover what was there. Over the scene (HUD_OVER) an element is drawn like
; printed text: a transparent blit a character, again wherever a restored or drawn rectangle
; reaches its rows (pt_mark marks them; pt_used stays set) and, when its value changes, after
; its background is restored.

; Use the HUD in the table at r4:rr0 (its bank, and its address in MMU4's window), or none
; when rr0 is 0: copy it to hud_on.., hud_els and hud_text, set the view and move the camera
; with it (cam_y is the world row at the screen's top), and draw both pages afresh.
hud_set:
        mov r3, view_y0         ; the old view's top
        push r3
        clr r3
        mov hud_on, r3
        cmpw rr0, #0
        br z, .view
        mov MMU4, r4
        movw rr2, #hud_on       ; the place, height, paper, count and text length
        movw rr8, #5
        call .copy
        clr r8                  ; the elements
        mov r4, hud_n
        mov r9, r4
        mult rr8, #EL_SIZE
        movw rr2, #hud_els
        call .copy
        clr r8                  ; and their text
        mov r4, hud_tlen
        mov r9, r4
        movw rr2, #hud_text
        call .copy
.view:  mov r0, hud_on
        mov r1, hud_h
        clr r2                  ; r2, r3: the view's top and height
        mov r3, #SCREEN_H
        cmp r0, #0
        br z, .set
        cmp r0, #HUD_OVER
        br nz, .band
        mov r4, #1              ; over the scene: pt_mark marks the rows actors reach
        mov pt_used, r4
        br .set
.band:  sub r3, r1
        clr r4                  ; the band's top: 0,
        cmp r0, #HUD_TOP
        br nz, .bottom
        mov r2, r1              ;   the view below it,
        br .y0
.bottom:
        mov r4, r3              ;   or below the view
.y0:    mov hud_y0, r4
.set:   mov view_y0, r2
        mov view_h, r3
        pop r4                  ; the camera keeps its place in the world
        movw rr0, cam_y
        add r1, r4
        adc r0, #0
        sub r1, r2
        sbc r0, #0
        movw cam_y, rr0
        jmp redraw_all
; Copy rr8 bytes from rr0 to rr2.
.copy:  cmpw rr8, #0
        br z, .done
        mov r4, (rr0)+
        mov (rr2)+, r4
        decw rr8
        br .copy
.done:  ret

; Before the page (back_page, bl_page) is drawn: look at each number's value, and if it
; changed, mark it to be drawn on both pages (and, over the scene, restored first); over the
; scene, restore the background under each element marked to be restored on this page, unless
; the open text box covers it, and mark it to be drawn. The actors are drawn after, as on
; every frame.
hud_pre:
        push r5
        push r6
        call .go
        pop r6
        pop r5
        ret
.go:    call page_bit           ; r6 = this page's EF_DRAW bit
        movw rr12, #hud_els
        mov r5, hud_n
        cmp r5, #0
        jmp z, .out
.el:    mov r0, E_KIND(rr12)
        cmp r0, #EK_NUMBER
        br nz, .wipe
        clr r0                  ; its value now
        mov r1, E_VAR(rr12)
        call var_at
        movw rr0, @rr2
        mov r2, E_LAST(rr12)
        mov r3, E_LAST+1(rr12)
        cmpw rr0, rr2
        br z, .wipe
        mov E_LAST(rr12), r0
        mov E_LAST+1(rr12), r1
        mov r4, E_FLAGS(rr12)
        or r4, #EF_DRAW * 3     ; both pages
        mov r0, hud_on
        cmp r0, #HUD_OVER
        br nz, .mark
        or r4, #EF_WIPE * 3
.mark:  mov E_FLAGS(rr12), r4
        mov r4, #3
        mov hud_dirty, r4
.wipe:  mov r4, E_FLAGS(rr12)
        mov r0, r6              ; this page's EF_WIPE bit
        sll r0
        sll r0
        and r0, r4
        br z, .next
        mov r1, E_Y(rr12)
        mov r3, #8
        call box_over
        cmp r4, #0
        br nz, .next            ; under the open box: later
        mov r4, E_FLAGS(rr12)
        com r0
        and r4, r0
        or r4, r6
        mov E_FLAGS(rr12), r4
        call el_width           ; r2
        mov r0, E_X(rr12)
        mov r1, E_Y(rr12)
        mov r3, #8
        call bg_blit
        mov r1, E_Y(rr12)
        mov r3, #8
        call mark_rows          ; printed text there is drawn again
.next:  addw rr12, #EL_SIZE
        dec r5
        jmp nz, .el
.out:   ret

; After the actors: draw the HUD on the page (back_page, bl_page), then the printed text.
hud_print_draw:
        call hud_draw
        mov r4, pt_used
        cmp r4, #0
        br z, .out
        jmp print_draw
.out:   ret

; Draw what of the HUD this page needs: everything after a full redraw of the HUD
; (hud_all: a new HUD, a screen effect, the text box closing), each element marked for this
; page, and over the scene each element in a row of printed text marked (pt_mark: a
; rectangle restored or drawn reached it, or the whole screen was drawn). Not under the
; open text box, which draws everything again as it closes. Marks the rows it draws in, so
; printed text there is drawn on top.
hud_draw:
        mov r4, hud_on
        cmp r4, #0
        br nz, .go
        ret
.go:    push r5
        push r6
        call .run
        pop r6
        pop r5
        ret
.run:   call rows_ptr           ; the rows marked on this page before the HUD adds any
        movw rr0, @rr8
        movw hud_mark, rr0
        call page_bit           ; r6 = this page's EF_DRAW bit, r1 its hud_all bit
        mov r4, hud_all         ; nothing new for this page: nothing to look at (over the
        or r4, hud_dirty        ;   scene, unless rows were marked)
        and r4, r1
        br nz, .some
        mov r4, hud_on
        cmp r4, #HUD_OVER
        br nz, .none
        movw rr2, hud_mark
        cmpw rr2, #0
        br nz, .some
.none:  ret
.some:  mov r4, hud_all
        mov r0, r4
        and r0, r1
        mov hud_pg, r0
        com r1
        and r4, r1
        mov hud_all, r4
        mov r4, hud_dirty
        and r4, r1
        mov hud_dirty, r4
        mov r4, hud_on
        cmp r4, #HUD_OVER
        br z, .els
        mov r1, hud_y0          ; a band under the open box waits for it to close
        mov r3, hud_h
        call box_over
        cmp r4, #0
        jmp nz, .keep
        mov r4, hud_pg
        cmp r4, #0
        br z, .els
        call band_fill
        mov r1, hud_y0
        mov r3, hud_h
        call mark_rows
.els:   movw rr12, #hud_els
        mov r5, hud_n
        cmp r5, #0
        br z, .out
.el:    mov r0, hud_pg          ; drawn: everything,
        cmp r0, #0
        br nz, .draw
        mov r0, E_FLAGS(rr12)   ; or this element,
        and r0, r6
        br nz, .draw
        mov r0, hud_on          ; or, over the scene, its rows
        cmp r0, #HUD_OVER
        br nz, .next
        mov r1, E_Y(rr12)
        mov r3, #8
        call row_span
        movw rr0, hud_mark
        andw rr0, rr8
        cmpw rr0, #0
        br z, .next
.draw:  mov r1, E_Y(rr12)
        mov r3, #8
        call box_over
        cmp r4, #0
        br nz, .next
        mov r4, E_FLAGS(rr12)
        mov r0, r6
        com r0
        and r4, r0
        mov E_FLAGS(rr12), r4
        call el_draw
        mov r1, E_Y(rr12)
        mov r3, #8
        call mark_rows
.next:  addw rr12, #EL_SIZE
        dec r5
        jmp nz, .el
.out:   ret
.keep:  mov r4, hud_all         ; keep this page's mark for after the box
        or r4, hud_pg
        mov hud_all, r4
        ret

; r6 = this page's (back_page's) EF_DRAW bit, r1 its bit in hud_all. Uses r4.
page_bit:
        mov r6, #EF_DRAW
        mov r1, #1
        mov r4, back_page
        cmp r4, #0
        br z, .out
        sll r6
        sll r1
.out:   ret

; Draw the element at rr12 on the page: its cells, from x E_X, 6 pixels apart, at row E_Y.
; Shown, its text or its number (padded to E_LEN cells); hidden in a band, blank cells. In a
; band, opaque, the ink on the band's paper; over the scene, transparent, spaces not drawn.
; Uses r0-r4, r7-r11, rr14.
el_draw:
        movw rr8, #pt_buf       ; its cells, written out in pt_buf
        mov r2, E_LEN(rr12)
        mov r4, E_FLAGS(rr12)
        bbs r4, #0, .shown      ; EF_SHOWN
        mov r4, hud_on
        cmp r4, #HUD_OVER
        br nz, .blank
        ret                     ; hidden over the scene: nothing (hud_pre restored it)
.blank: mov r4, #' '
.b:     mov (rr8)+, r4
        dbnz r2, .b
        br .cells
.shown: mov r4, E_KIND(rr12)
        cmp r4, #EK_NUMBER
        br z, .num
        movw rr0, #hud_text     ; text: from hud_text
        mov r4, E_TEXT(rr12)
        add r1, r4
        adc r0, #0
.t:     mov r4, (rr0)+
        mov (rr8)+, r4
        dbnz r2, .t
        br .cells
.num:   mov r0, E_LAST(rr12)    ; a number: in decimal at text_num
        mov r1, E_LAST+1(rr12)
        call format_num
        movw rr0, #text_num     ; r2 = its length
        clr r2
.len:   mov r4, (rr0)+
        cmp r4, #0
        br z, .lend
        inc r2
        br .len
.lend:  movw rr8, #pt_buf
        mov r3, E_LEN(rr12)
        cmp r2, r3
        br nc, .digits          ; as wide as its cells or wider: no padding
        mov r4, E_STYLE(rr12)
        and r4, #ES_PAD
        br z, .digits           ; padded after it
        mov r0, #'0'
        cmp r4, #ES_ZERO
        br z, .pad
        mov r0, #' '
.pad:   sub r3, r2              ; zeros or spaces before it
.p:     mov (rr8)+, r0
        dbnz r3, .p
.digits:
        movw rr0, #text_num     ; then its characters, then spaces, to E_LEN cells
        movw rr2, #pt_buf
        mov r4, E_LEN(rr12)
        add r3, r4
        adc r2, #0
.d:     cmpw rr8, rr2
        br z, .cells
        mov r4, (rr0)+
        cmp r4, #0
        br nz, .put
        decw rr0                ; its end: stay there
        mov r4, #' '
.put:   mov (rr8)+, r4
        br .d
.cells: mov r4, hud_on
        cmp r4, #HUD_OVER
        br z, .over
        mov r4, hud_paper       ; a band: pen 0 the paper, pen 3 the ink (3 dark, 0 light)
        mov r0, E_STYLE(rr12)
        bbs r0, #7, .light
        or r4, #$C0
.light: call pal_fx
        mov DMPL, r4
        mov r7, #DMC_OPAQUE
        mov r9, #6 - 1          ; the whole cell
        br .go
.over:  mov r4, #PALETTE        ; over the scene: as printed text
        mov r0, E_STYLE(rr12)
        bbc r0, #7, .dark
        mov r4, #PALETTE_LIGHT
.dark:  call pal_fx
        mov DMPL, r4
        mov r7, #DMC_TRANSPARENT
        mov r9, #5 - 1          ; the glyph
.go:    movw rr14, #pt_buf
        mov r4, E_X(rr12)
        mov r8, r4
        mov r4, E_LEN(rr12)
        mov r11, r4
.c:     mov r4, (rr14)+
        cmp r7, #DMC_OPAQUE
        br z, .blit
        cmp r4, #' '
        br z, .skip
.blit:  mov r2, r8
        mov r3, E_Y(rr12)
        mov r1, r9
        call glyph_blit
.skip:  add r8, #6
        dec r11
        br nz, .c
        ret

; r2 = the element at rr12's width on the screen: 6 pixels a cell.
el_width:
        mov r2, E_LEN(rr12)
        mov r4, r2
        sll r2
        add r2, r4
        sll r2
        ret

; Fill the band on the page with its paper, by the CPU (hud_y0 and hud_h are multiples of
; 4: whole VRAM bytes), through the screen effect. Uses r0-r4, r7-r11.
band_fill:
        mov r0, hud_paper       ; every pen the paper's shade: a byte of 4 pixels of it
        mov r4, r0
        mov r7, #3
.sh:    sll r4
        sll r4
        or r4, r0
        dbnz r7, .sh
        call pal_fx
        mov r0, r4
        movw rr8, #VRAM0
        mov r4, back_page
        cmp r4, #0
        br z, .p0
        addw rr8, #PAGE_BYTES
.p0:    mov r4, hud_y0          ; a screen column is 40 bytes, 4 rows a byte
        srl r4
        srl r4
        add r9, r4
        adc r8, #0
        mov r3, hud_h
        srl r3
        srl r3
        mov r2, #SCREEN_W
.col:   movw rr10, rr8
        mov r7, r3
.b:     mov (rr10)+, r0
        dbnz r7, .b
        addw rr8, #40
        dbnz r2, .col
        ret

; r4 = not 0 if the text box is open and covers any of screen rows r1 .. r1 + r3 - 1.
box_over:
        mov r4, text_open
        cmp r4, #0
        br z, .out
        push r0
        mov r0, tb_top
        mov r4, r0
        add r4, #BOX_H
        cmp r1, r4
        br nc, .no              ; they start below the box
        mov r4, r1
        add r4, r3
        cmp r0, r4
        br nc, .no              ; they end above it
        pop r0
        mov r4, #1
        ret
.no:    pop r0
        clr r4
.out:   ret

; Mark the rows of printed text that screen rows r1 .. r1 + r3 - 1 reach to be drawn again
; on this page (pt_rows). Uses r0-r4, r8, r9.
mark_rows:
        call row_span
        movw rr2, rr8
        call rows_ptr
        movw rr0, @rr8
        orw rr0, rr2
        movw @rr8, rr0
        ret

; rr8 = this page's (back_page's) rows to draw again, in pt_rows. Uses r4.
rows_ptr:
        movw rr8, #pt_rows
        mov r4, back_page
        sll r4
        add r9, r4
        adc r8, #0
        ret

; rr8 = the rows of printed text (12 pixels apart, bit n: row n) that screen rows r1 .. r1 +
; r3 - 1 (r3 > 0) reach. Uses r0-r4.
row_span:
        add r3, r1
        dec r3                  ; the last screen row
        call .d12
        mov r0, r4              ; the first row of text
        mov r1, r3
        call .d12
        sub r4, r0
        inc r4
        mov r1, r4              ; how many
        mov r4, r0
        call row_bit            ; rr2 = the first's bit
        movw rr8, #0
.b:     orw rr8, rr2
        sll r3
        rlc r2
        dbnz r1, .b
        ret
; r4 = r1 / 12. Uses r1.
.d12:   clr r4
.dl:    cmp r1, #PT_ROW_H
        br c, .dd
        sub r1, #PT_ROW_H
        inc r4
        br .dl
.dd:    ret

; The total of some dice: ARG0 of them, with ARG1 sides each.
roll:   movw rr12, ARG0         ; the dice left to roll
        movw rr14, #0           ; the total
.die:   call api_random         ; rr0 = 0 to 65535
        movw rr2, ARG1
        call api_div            ; rr8 = what's left over: 0 to sides - 1
        addw rr14, rr8
        incw rr14               ; so 1 to sides
        decw rr12
        br nz, .die
        movw rr0, rr14          ; what the script gets
        ret

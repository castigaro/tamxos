-- Stage 2: memory map, video mode, kernel load, long mode and the hand-over to the kernel.
bits 16
org 0x7E00

BOOT_INFO      equ 0x9000
BOOT_INFO_SIZE equ 1000
BI_MAP_ADDR    equ 984
BI_MAP_COUNT   equ 992
E820_SEG       equ 0x2000
E820_MAX       equ 2730
BI_MODE_COUNT  equ 848
BI_MODES       equ 856
BI_BOOT_MATCH  equ 820
BI_BOOT_GUID   equ 824
BOOT_MATCH_DISK equ 1
BOOT_MATCH_MBR  equ 3
PART_BASE      equ 0x7DA8
GPT_BUF        equ 0x9800
VBE_INFO       equ 0x9400
VBE_CTRL       equ 0x9600
KERNEL_SECTORS equ 0x7DB0
STAGE2_SECTORS equ 0x7DB4
STAGE2_LBA     equ 34
MARKER_LBA     equ 8191
KERNEL_STAGING equ 0x10000
KERNEL_LOAD    equ 0x100000
PML4           equ 0x1000
PDPT           equ 0x2000
PD0            equ 0x3000
COM1           equ 0x3F8
BOOT_MAGIC_LO  equ 0x4F532121
BOOT_MAGIC_HI  equ 0x54616D58

start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    sti
    mov [boot_drive], dl

    call serial_init
    mov si, msg_start
    call puts

    in al, 0x92
    or al, 2
    and al, 0xFE
    out 0x92, al

    mov di, BOOT_INFO
    xor al, al
    mov cx, BOOT_INFO_SIZE
    rep stosb
    mov dword [BOOT_INFO + 0], BOOT_MAGIC_LO
    mov dword [BOOT_INFO + 4], BOOT_MAGIC_HI

    -- The map goes to 64 KiB of its own at 0x20000, above the kernel's staging chunk, read through ds and es at its segment.
    mov ax, E820_SEG
    mov ds, ax
    mov es, ax
    xor di, di
    xor ebx, ebx
    xor bp, bp
.e820_loop:
    mov eax, 0xE820
    mov ecx, 24
    mov edx, 0x534D4150
    mov dword [di + 20], 1
    int 0x15
    jc .e820_done
    cmp eax, 0x534D4150
    jne .e820_done
    cmp ecx, 20
    jb .e820_next
    inc bp
    add di, 24
    cmp bp, E820_MAX
    jae .e820_done
.e820_next:
    test ebx, ebx
    jnz .e820_loop
.e820_done:
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov dword [BOOT_INFO + BI_MAP_ADDR], E820_SEG * 16
    mov [BOOT_INFO + BI_MAP_COUNT], bp
    mov si, msg_e820
    call puts

    -- From a partition, the disk's MBR signature and the partition's first sector name the boot disk.
    mov eax, [PART_BASE]
    or eax, [PART_BASE + 4]
    jz .whole_disk
    mov word [dap_count], 1
    mov word [dap_off], GPT_BUF
    mov word [dap_seg], 0
    mov dword [dap_lba], 0
    mov si, dap
    mov ah, 0x42
    mov dl, [boot_drive]
    int 0x13
    jc .no_gpt
    mov eax, [GPT_BUF + 0x1B8]
    mov [BOOT_INFO + BI_BOOT_GUID], eax
    mov eax, [PART_BASE]
    mov [BOOT_INFO + BI_BOOT_GUID + 8], eax
    mov eax, [PART_BASE + 4]
    mov [BOOT_INFO + BI_BOOT_GUID + 12], eax
    mov dword [BOOT_INFO + BI_BOOT_MATCH], BOOT_MATCH_MBR
    mov si, msg_part
    call puts
    jmp .no_gpt
.whole_disk:
    -- The disk GUID of the boot drive's GPT tells the kernel which disk it was loaded from.
    mov word [dap_count], 1
    mov word [dap_off], GPT_BUF
    mov word [dap_seg], 0
    mov dword [dap_lba], 1
    mov si, dap
    mov ah, 0x42
    mov dl, [boot_drive]
    int 0x13
    jc .no_gpt
    mov eax, [GPT_BUF]
    cmp eax, 0x20494645
    jne .no_gpt
    mov eax, [GPT_BUF + 4]
    cmp eax, 0x54524150
    jne .no_gpt
    mov si, GPT_BUF + 56
    mov di, BOOT_INFO + BI_BOOT_GUID
    mov cx, 16
    rep movsb
    mov dword [BOOT_INFO + BI_BOOT_MATCH], BOOT_MATCH_DISK
    mov si, msg_gpt
    call puts
.no_gpt:

    movzx eax, word [STAGE2_SECTORS]
    add eax, STAGE2_LBA
    mov ecx, MARKER_LBA
    sub ecx, eax
    add eax, [PART_BASE]
    mov [dap_lba], eax
    mov edx, [PART_BASE + 4]
    mov [dap_lba + 4], edx
    mov eax, [KERNEL_SECTORS]
    cmp eax, ecx
    ja load_fail
    mov [sectors_left], eax
    mov dword [copy_dst], KERNEL_LOAD
.load_loop:
    mov eax, [sectors_left]
    test eax, eax
    jz .load_done
    mov cx, 64
    cmp eax, 64
    jae .load_chunk
    mov cx, ax
.load_chunk:
    mov [dap_count], cx
    mov [chunk], cx
    mov word [dap_off], 0
    mov word [dap_seg], 0x1000
    mov si, dap
    mov ah, 0x42
    mov dl, [boot_drive]
    int 0x13
    jc load_fail
    mov eax, [copy_dst]
    mov [copy_dst_lo], ax
    shr eax, 16
    mov [copy_dst_mid], al
    mov [copy_dst_hi], ah
    mov cx, [chunk]
    shl cx, 8
    mov si, copy_gdt
    mov ah, 0x87
    int 0x15
    jc load_fail
    movzx eax, word [chunk]
    sub [sectors_left], eax
    add [dap_lba], eax
    shl eax, 9
    add [copy_dst], eax
    jmp .load_loop
.load_done:
    mov si, msg_loaded
    call puts

    -- The video mode comes last, so that the messages before it reach the screen.
    mov si, msg_video
    call puts
    -- The BIOS's own mode list comes first; the fixed numbers exist only in QEMU's video BIOS.
    mov dword [VBE_CTRL], 0x32454256
    mov word [vbe_version], 0
    mov word [vbe_pick], 0
    mov word [vbe_best_w], 0
    mov word [vbe_best_h], 0
    mov ax, 0x4F00
    mov di, VBE_CTRL
    int 0x10
    cmp ax, 0x004F
    jne .vbe_fixed
    mov ax, [VBE_CTRL + 4]
    mov [vbe_version], ax
    mov ax, [VBE_CTRL + 14]
    mov [vbe_list_off], ax
    mov ax, [VBE_CTRL + 16]
    mov [vbe_list_seg], ax
.vbe_scan:
    mov si, [vbe_list_off]
    mov ax, [vbe_list_seg]
    mov ds, ax
    mov cx, [si]
    xor ax, ax
    mov ds, ax
    add si, 2
    mov [vbe_list_off], si
    cmp cx, 0xFFFF
    je .vbe_scanned
    call vbe_check
    test ax, ax
    jz .vbe_scan
    call vbe_note
    jmp .vbe_scan
.vbe_scanned:
    mov cx, [vbe_pick]
    test cx, cx
    jz .vbe_fixed
    call vbe_set
    cmp ax, 0x004F
    je .vbe_done
.vbe_fixed:
    mov si, vbe_modes
.vbe_next:
    mov cx, [si]
    test cx, cx
    jz .vbe_none
    mov [vbe_fixed_at], si
    call vbe_check
    test ax, ax
    jz .vbe_try_next
    call vbe_set
    cmp ax, 0x004F
    je .vbe_done
.vbe_try_next:
    mov si, [vbe_fixed_at]
    add si, 2
    jmp .vbe_next
.vbe_none:
    mov si, msg_vbe_none
    call puts
.vbe_done:

    mov di, PML4
    xor al, al
    mov cx, 0x6000
    rep stosb
    mov dword [PML4], PDPT | 3
    mov dword [PDPT + 0], PD0 + 0x0000 | 3
    mov dword [PDPT + 8], PD0 + 0x1000 | 3
    mov dword [PDPT + 16], PD0 + 0x2000 | 3
    mov dword [PDPT + 24], PD0 + 0x3000 | 3
    mov di, PD0
    mov eax, 0x83
    mov cx, 2048
.pd_loop:
    mov [di], eax
    add eax, 0x200000
    add di, 8
    dec cx
    jnz .pd_loop

    cli
    lgdt [gdtr]
    mov eax, cr0
    or eax, 1
    mov cr0, eax
    jmp dword 0x08:pm_start

load_fail:
    mov si, msg_load_fail
    call puts
halt16:
    hlt
    jmp halt16

-- Asks the BIOS about mode cx: ax is 1 for a 32-bit linear mode from 640x480 to 4096x2400, else 0.
vbe_check:
    mov [vbe_mode], cx
    mov ax, 0x4F01
    mov di, VBE_INFO
    int 0x10
    mov cx, [vbe_mode]
    cmp ax, 0x004F
    jne .no
    mov ax, [VBE_INFO + 0]
    and ax, 0x91
    cmp ax, 0x91
    jne .no
    mov al, [VBE_INFO + 25]
    cmp al, 32
    jne .no
    mov ax, [VBE_INFO + 18]
    cmp ax, 640
    jb .no
    cmp ax, 4096
    ja .no
    mov ax, [VBE_INFO + 20]
    cmp ax, 480
    jb .no
    cmp ax, 2400
    ja .no
    mov ax, 1
    ret
.no:
    xor ax, ax
    ret

-- Lists the mode vbe_check just read in the BootInfo and keeps it in vbe_pick when it is the mode screen_pref names, else when it is wider, or as wide and taller, than the best so far.
vbe_note:
    mov bx, [BOOT_INFO + BI_MODE_COUNT]
    cmp bx, 32
    jae .compare
    shl bx, 2
    mov ax, [VBE_INFO + 20]
    mov [BOOT_INFO + BI_MODES + bx], ax
    mov ax, [VBE_INFO + 18]
    mov [BOOT_INFO + BI_MODES + 2 + bx], ax
    mov ax, [BOOT_INFO + BI_MODE_COUNT]
    inc ax
    mov [BOOT_INFO + BI_MODE_COUNT], ax
.compare:
    mov ax, [screen_pref_w]
    test ax, ax
    jz .largest
    cmp ax, [VBE_INFO + 18]
    jne .largest
    mov ax, [screen_pref_h]
    cmp ax, [VBE_INFO + 20]
    jne .largest
    mov ax, [vbe_mode]
    mov [vbe_pick], ax
    mov word [vbe_best_w], 0xFFFF
    mov word [vbe_best_h], 0xFFFF
    ret
.largest:
    mov ax, [VBE_INFO + 18]
    cmp ax, [vbe_best_w]
    jb .done
    ja .better
    mov ax, [VBE_INFO + 20]
    cmp ax, [vbe_best_h]
    jbe .done
.better:
    mov ax, [vbe_mode]
    mov [vbe_pick], ax
    mov ax, [VBE_INFO + 18]
    mov [vbe_best_w], ax
    mov ax, [VBE_INFO + 20]
    mov [vbe_best_h], ax
.done:
    ret

-- Sets mode cx with its linear framebuffer and fills the BootInfo's framebuffer fields; ax is 0x004F on success.
vbe_set:
    mov [vbe_mode], cx
    mov ax, 0x4F01
    mov di, VBE_INFO
    int 0x10
    cmp ax, 0x004F
    jne .done
    mov bx, [vbe_mode]
    or bx, 0x4000
    mov ax, 0x4F02
    int 0x10
    cmp ax, 0x004F
    jne .done
    mov eax, [VBE_INFO + 40]
    mov [BOOT_INFO + 8], eax
    mov dword [BOOT_INFO + 12], 0
    movzx eax, word [VBE_INFO + 16]
    cmp word [vbe_version], 0x0300
    jb .pitch
    movzx ecx, word [VBE_INFO + 50]
    test ecx, ecx
    jz .pitch
    mov eax, ecx
.pitch:
    mov [BOOT_INFO + 16], eax
    movzx eax, word [VBE_INFO + 18]
    mov [BOOT_INFO + 20], eax
    movzx eax, word [VBE_INFO + 20]
    mov [BOOT_INFO + 24], eax
    mov dword [BOOT_INFO + 28], 32
    mov si, msg_vbe_ok
    call serial_puts
    mov ax, 0x004F
.done:
    ret

serial_init:
    mov dx, COM1 + 1
    mov al, 0
    out dx, al
    mov dx, COM1 + 3
    mov al, 0x80
    out dx, al
    mov dx, COM1 + 0
    mov al, 1
    out dx, al
    mov dx, COM1 + 1
    mov al, 0
    out dx, al
    mov dx, COM1 + 3
    mov al, 0x03
    out dx, al
    mov dx, COM1 + 2
    mov al, 0xC7
    out dx, al
    mov dx, COM1 + 4
    mov al, 0x03
    out dx, al
    ret

serial_putc:
    mov ah, al
    mov dx, COM1 + 5
.wait:
    in al, dx
    test al, 0x20
    jz .wait
    mov al, ah
    mov dx, COM1
    out dx, al
    ret

-- Writes the message to COM1 and through the BIOS to the screen.
puts:
    push si
    call serial_puts
    pop si
.next:
    lodsb
    or al, al
    jz .done
    mov ah, 0x0E
    mov bx, 0x0007
    int 0x10
    jmp .next
.done:
    ret

serial_puts:
.next:
    lodsb
    or al, al
    jz .done
    call serial_putc
    jmp .next
.done:
    ret

bits 32
pm_start:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov esp, 0x7C00
    mov eax, cr4
    or eax, 0x20
    mov cr4, eax
    mov eax, PML4
    mov cr3, eax
    mov ecx, 0xC0000080
    rdmsr
    or eax, 0x100
    wrmsr
    mov eax, cr0
    or eax, 0x80000000
    mov cr0, eax
    jmp 0x18:lm_start

bits 64
lm_start:
    mov ax, 0x20
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov rsp, 0x7C00
    mov rsi, msg_long
    call lm_puts
    mov ecx, [KERNEL_SECTORS]
    test ecx, ecx
    jz .no_kernel
    mov rsi, msg_jump
    call lm_puts
    mov rdi, BOOT_INFO
    mov rax, KERNEL_LOAD
    jmp rax
.no_kernel:
    mov rsi, msg_no_kernel
    call lm_puts
.halt:
    hlt
    jmp .halt

lm_puts:
.next:
    mov bl, [rsi]
    test bl, bl
    jz .done
    mov dx, COM1 + 5
.wait:
    in al, dx
    test al, 0x20
    jz .wait
    mov al, bl
    mov dx, COM1
    out dx, al
    inc rsi
    jmp .next
.done:
    ret

align 8
gdt:
    dq 0
    dq 0x00CF9A000000FFFF
    dq 0x00CF92000000FFFF
    dq 0x00209A0000000000
    dq 0x0000920000000000
gdt_end:
gdtr:
    dw gdt_end - gdt - 1
    dd gdt

vbe_modes: dw 0x144, 0x143, 0x142, 0
vbe_version:  dw 0
vbe_pick:     dw 0
vbe_best_w:   dw 0
vbe_best_h:   dw 0
-- The mode screen chose for the next boot as width << 16 | height, 0 for the largest; the kernel finds the field by its tag.
screen_tag:   db "TXSM"
screen_pref_h: dw 0
screen_pref_w: dw 0
vbe_mode:     dw 0
vbe_fixed_at: dw 0
vbe_list_off: dw 0
vbe_list_seg: dw 0

align 4
dap:
    db 0x10
    db 0
dap_count:
    dw 0
dap_off:
    dw 0
dap_seg:
    dw 0
dap_lba:
    dq 0

boot_drive:   db 0
sectors_left: dd 0
copy_dst:     dd 0
chunk:        dw 0

-- Descriptor table for int 15h AH=87h, which copies each chunk from the staging buffer to its place above 1 MiB.
align 8
copy_gdt:
    dq 0
    dq 0
    dw 0xFFFF
    dw 0
    db 1
    db 0x93
    db 0
    db 0
    dw 0xFFFF
copy_dst_lo:
    dw 0
copy_dst_mid:
    db 0
    db 0x93
    db 0
copy_dst_hi:
    db 0
    dq 0
    dq 0

msg_start:     db "stage2: start", 13, 10, 0
msg_e820:      db "stage2: memory map collected", 13, 10, 0
msg_video:     db "stage2: video mode", 13, 10, 0
msg_vbe_ok:    db "stage2: framebuffer set", 13, 10, 0
msg_vbe_none:  db "stage2: no 32-bit linear framebuffer, serial only", 13, 10, 0
msg_part:      db "stage2: boot partition", 13, 10, 0
msg_gpt:       db "stage2: boot disk guid", 13, 10, 0
msg_loaded:    db "stage2: kernel loaded", 13, 10, 0
msg_load_fail: db "stage2: kernel load failed", 13, 10, 0
msg_long:      db "stage2: long mode", 13, 10, 0
msg_jump:      db "stage2: jumping to kernel", 13, 10, 0
msg_no_kernel: db "stage2: no kernel in image, halting", 13, 10, 0

times 4096 - ($ - $$) db 0

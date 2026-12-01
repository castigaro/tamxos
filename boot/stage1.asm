-- Stage 1: master boot record, or the boot sector of a TamXOs partition. Loads stage 2 from LBA 34 past part_base with the BIOS LBA read service and jumps to it.
bits 16
org 0x7C00

STAGE2_LOAD equ 0x7E00
STAGE2_LBA  equ 34

    jmp start
    -- Some BIOSes patch a FAT parameter block into a USB stick's boot sector, so the code starts behind it.
    times 0x5A - ($ - $$) db 0

start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    sti
    mov [boot_drive], dl
    -- A T in the corner shows that the BIOS ran the boot sector.
    mov ax, 0x0E54
    mov bx, 0x0007
    int 0x10

    mov eax, [part_base]
    add eax, STAGE2_LBA
    mov [dap_lba], eax
    mov eax, [part_base + 4]
    mov [dap_lba + 4], eax
    mov ax, [stage2_sectors]
    mov [dap_count], ax
    mov si, dap
    mov ah, 0x42
    mov dl, [boot_drive]
    int 0x13
    jc fail
    mov dl, [boot_drive]
    jmp 0x0000:STAGE2_LOAD

fail:
    mov si, msg_fail
.next:
    lodsb
    or al, al
    jz .halt
    mov ah, 0x0E
    mov bx, 0x0007
    int 0x10
    jmp .next
.halt:
    hlt
    jmp .halt

msg_fail: db "TamXOs: stage 2 read failed", 0

align 4
dap:
    db 0x10
    db 0
dap_count:
    dw 0
    dw STAGE2_LOAD
    dw 0
dap_lba:
    dq STAGE2_LBA

boot_drive: db 0

times 0x1A4 - ($ - $$) db 0
-- The tag tells install and install-part that this stage 1 reads part_base, the first sector of its partition, 0 on a whole disk.
part_tag:       db "TXPB"
part_base:      dq 0
kernel_sectors: dd 0
stage2_sectors: dw 0
times 0x1FE - ($ - $$) db 0
dw 0xAA55

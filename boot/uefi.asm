-- UEFI loader BOOTX64.EFI: a boot menu when other systems' loaders share its ESP, framebuffer, RSDP, memory map, ExitBootServices, then the kernel from this image at 1 MiB.
bits 64
org 0x1000

-- EFI_SYSTEM_TABLE: a 24-byte header, then the fields in the order of the UEFI specification.
ST_ConIn                equ 48
ST_ConOut               equ 64
ST_BootServices         equ 96
ST_NumberOfTableEntries equ 104
ST_ConfigurationTable   equ 112

-- EFI_BOOT_SERVICES: a 24-byte header, then one pointer per service.
BS_AllocatePages        equ 40
BS_GetMemoryMap         equ 56
BS_AllocatePool         equ 64
BS_FreePool             equ 72
BS_HandleProtocol       equ 152
BS_LoadImage            equ 200
BS_StartImage           equ 208
BS_ExitBootServices     equ 232
BS_Stall                equ 248
BS_SetWatchdogTimer     equ 256
BS_LocateProtocol       equ 320

-- EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL, EFI_SIMPLE_TEXT_INPUT_PROTOCOL and the scan codes of EFI_INPUT_KEY.
TEXT_OutputString       equ 8
TEXT_ClearScreen        equ 48
TEXT_IN_ReadKeyStroke   equ 8
SCAN_UP                 equ 1
SCAN_DOWN               equ 2

-- EFI_SIMPLE_FILE_SYSTEM_PROTOCOL and EFI_FILE_PROTOCOL.
SFS_OpenVolume          equ 8
FILE_Open               equ 8
FILE_Close              equ 16
FILE_MODE_READ          equ 1

-- EFI_LOADED_IMAGE_PROTOCOL and the nodes of a device path: type, subtype, a 16-bit length; the hard drive node carries the partition signature.
LI_DeviceHandle         equ 24
DP_END                  equ 0x7F
DP_MEDIA                equ 4
DP_HARD_DRIVE           equ 1
HD_Signature            equ 24
HD_SignatureType        equ 41
HD_SIGNATURE_GUID       equ 2
DP_NODES_MAX            equ 64
DP_FILE_PATH            equ 4
-- The end node 7F FF 04 00 as one dword.
DP_END_NODE             equ 0x0004FF7F
-- A chained loader's device path: the ESP's nodes in up to DP_NODES_ROOM bytes, then the file node and the end.
DP_BUF_SIZE             equ 1024
DP_NODES_ROOM           equ 768

-- The boot menu: TamXOs and up to five other loaders, 3 s in steps of 10 ms.
MENU_MAX                equ 6
MENU_SECS_DEFAULT       equ 5
MENU_SECS_MAX           equ 60
MENU_STEPS_PER_S        equ 100
MENU_STEP_US            equ 10000
MENU_FAIL_US            equ 2000000

-- EFI_GRAPHICS_OUTPUT_PROTOCOL, its Mode and EFI_GRAPHICS_OUTPUT_MODE_INFORMATION.
GOP_QueryMode           equ 0
GOP_SetMode             equ 8
GOP_Mode                equ 24
MODE_MaxMode            equ 0
MODE_Mode               equ 4
MODE_Info               equ 8
MODE_FrameBufferBase    equ 24
INFO_HorizontalResolution equ 4
INFO_VerticalResolution equ 8
INFO_PixelFormat        equ 12
INFO_PixelsPerScanLine  equ 32
PixelBlueGreenRedReserved8BitPerColor equ 1

-- EFI_CONFIGURATION_TABLE: VendorGuid, then VendorTable.
CT_VendorTable          equ 16
CT_SIZE                 equ 24

-- EFI_MEMORY_DESCRIPTOR; the firmware's DescriptorSize gives the stride.
MD_Type                 equ 0
MD_PhysicalStart        equ 8
MD_NumberOfPages        equ 24
MD_MIN_SIZE             equ 40

AllocateMaxAddress      equ 1
AllocateAddress         equ 2
EfiLoaderData           equ 2
EfiACPIReclaimMemory    equ 9
EfiACPIMemoryNVS        equ 10
EFI_MAX_TYPE            equ 15
-- Bit t set: type t is usable memory (loader, boot services, conventional).
USABLE_TYPES            equ 0x9E
-- Bit t set: the kernel may overwrite type t after ExitBootServices (usable types and ACPI NVS, see kernel/efimap.tmxl).
KERNEL_OK_TYPES         equ 0x49E

EFI_LOAD_ERROR          equ 0x8000000000000001
EFI_INVALID_PARAMETER   equ 0x8000000000000002
EFI_BUFFER_TOO_SMALL    equ 0x8000000000000005

-- BootInfo, as in kernel/boot_info.tmxl.
BI_MAGIC                equ 0
BI_FB_ADDR              equ 8
BI_FB_PITCH             equ 16
BI_FB_WIDTH             equ 20
BI_FB_HEIGHT            equ 24
BI_FB_BPP               equ 28
BI_E820_COUNT           equ 32
BI_E820                 equ 40
BI_RSDP                 equ 808
BI_FIRMWARE             equ 816
BI_BOOT_MATCH           equ 820
BI_BOOT_GUID            equ 824
BI_EFI_SYSTEM           equ 840
BI_MODE_COUNT           equ 848
BI_MODES                equ 856
BI_MODES_MAX            equ 32
BI_MAP_ADDR             equ 984
BI_MAP_COUNT            equ 992
BOOT_MATCH_PART         equ 2
BOOT_MAGIC              equ 0x54616D584F532121
BOOT_FIRMWARE_UEFI      equ 1
E820_SIZE               equ 24
E820_USABLE             equ 1
E820_RESERVED           equ 2
E820_ACPI               equ 3
E820_NVS                equ 4

-- The loader's block: the BootInfo, the page tables (PML4, PDPT, four PDs) and a stack for the time after ExitBootServices.
BLOCK_PML4              equ 0x1000
BLOCK_PDPT              equ 0x2000
BLOCK_PD                equ 0x3000
BLOCK_STACK_TOP         equ 0xB000
BLOCK_PAGES             equ 11
BLOCK_BYTES             equ BLOCK_PAGES * 4096

KERNEL_LOAD             equ 0x100000
MAP_SLACK               equ 32
EXIT_TRIES              equ 2
STALL_US                equ 5000000
TEXT_MAX                equ 127
LA57                    equ 0x1000

efi_main:
    push rbx
    push rbp
    push rsi
    push rdi
    push r12
    push r13
    push r14
    push r15
    sub rsp, 56
    mov [rel saved_rsp], rsp
    cld
    mov [rel image_handle], rcx
    mov [rel system_table], rdx
    mov r15, [rdx + ST_BootServices]
    mov rax, [rdx + ST_ConOut]
    mov [rel con_out], rax
    lea rsi, [rel msg_hello]
    call print
    xor ecx, ecx
    xor edx, edx
    xor r8d, r8d
    xor r9d, r9d
    call [r15 + BS_SetWatchdogTimer]
    call boot_menu

    mov rax, cr4
    test eax, LA57
    lea rsi, [rel msg_paging]
    jnz fail
    mov rax, [rel kernel_size]
    test rax, rax
    lea rsi, [rel msg_no_kernel]
    jz fail
    cmp rax, [rel kernel_memory]
    ja fail

    mov rax, [rel kernel_memory]
    add rax, 4095
    shr rax, 12
    mov qword [rel kernel_addr], KERNEL_LOAD
    mov ecx, AllocateAddress
    mov edx, EfiLoaderData
    mov r8, rax
    lea r9, [rel kernel_addr]
    call [r15 + BS_AllocatePages]

    mov eax, 0xFFFFFFFF
    mov [rel block], rax
    mov ecx, AllocateMaxAddress
    mov edx, EfiLoaderData
    mov r8d, BLOCK_PAGES
    lea r9, [rel block]
    call [r15 + BS_AllocatePages]
    test rax, rax
    lea rsi, [rel msg_memory]
    jnz fail
    mov rdi, [rel block]
    mov ecx, BLOCK_BYTES
    xor eax, eax
    rep stosb

    call setup_gop
    call find_rsdp
    call find_boot_part
    call build_tables

    mov qword [rel map_size], 0
    lea rcx, [rel map_size]
    xor edx, edx
    lea r8, [rel map_key]
    lea r9, [rel desc_size]
    lea rax, [rel desc_version]
    mov [rsp + 32], rax
    call [r15 + BS_GetMemoryMap]
    mov rcx, EFI_BUFFER_TOO_SMALL
    cmp rax, rcx
    lea rsi, [rel msg_memory]
    jne fail
    mov rcx, [rel desc_size]
    cmp rcx, MD_MIN_SIZE
    jb fail
    mov rax, rcx
    shl rax, 5
    add rax, [rel map_size]
    mov [rel map_cap], rax
    xor edx, edx
    div rcx
    lea rax, [rax + rax*2 + 2]
    mov [rel work_cap], rax
    mov rdx, [rel map_cap]
    add rdx, 7
    and rdx, -8
    mov [rel work_off], rdx
    imul rax, rax, E820_SIZE
    add rax, rdx
    add rax, 4095
    shr rax, 12
    mov [rel map_pages], rax
    mov eax, 0xFFFFFFFF
    mov [rel map_buf], rax
    mov ecx, AllocateMaxAddress
    mov edx, EfiLoaderData
    mov r8, [rel map_pages]
    lea r9, [rel map_buf]
    call [r15 + BS_AllocatePages]
    test rax, rax
    lea rsi, [rel msg_memory]
    jnz fail

    mov rax, [rel block]
    lea rdx, [rax + BLOCK_BYTES]
    call check_free
    mov rax, [rel map_buf]
    mov rdx, [rel map_pages]
    shl rdx, 12
    add rdx, rax
    call check_free
    lea rax, [rel $$]
    mov rdx, rax
    add rdx, [rel kernel_offset]
    add rdx, [rel kernel_size]
    sub rax, 0x1000
    call check_free
    mov rax, 1
    shl rax, 32
    cmp rdx, rax
    lea rsi, [rel msg_high]
    ja fail

    mov byte [rel exit_tries], EXIT_TRIES
.get_map:
    mov rax, [rel map_cap]
    mov [rel map_size], rax
    lea rcx, [rel map_size]
    mov rdx, [rel map_buf]
    lea r8, [rel map_key]
    lea r9, [rel desc_size]
    lea rax, [rel desc_version]
    mov [rsp + 32], rax
    call [r15 + BS_GetMemoryMap]
    test rax, rax
    lea rsi, [rel msg_memory]
    jnz fail
    call covers
    test eax, eax
    lea rsi, [rel msg_area]
    jz fail
    mov rcx, [rel image_handle]
    mov rdx, [rel map_key]
    call [r15 + BS_ExitBootServices]
    mov byte [rel exit_called], 1
    test rax, rax
    jz exited
    mov rcx, EFI_INVALID_PARAMETER
    cmp rax, rcx
    jne fail
    dec byte [rel exit_tries]
    jnz .get_map
    jmp fail

-- Boot services are gone: own stack and tables, the kernel at 1 MiB, the memory map into the BootInfo, then the jump.
exited:
    cli
    mov rax, [rel block]
    lea rsp, [rax + BLOCK_STACK_TOP]
    call covers
    test eax, eax
    jz halt
    mov rax, [rel block]
    add rax, BLOCK_PML4
    mov cr3, rax
    lea rsi, [rel $$]
    add rsi, [rel kernel_offset]
    mov edi, KERNEL_LOAD
    mov rcx, [rel kernel_size]
    rep movsb
    mov rcx, [rel kernel_memory]
    sub rcx, [rel kernel_size]
    xor eax, eax
    rep stosb
    call convert
    mov rdi, [rel block]
    mov rax, BOOT_MAGIC
    mov [rdi + BI_MAGIC], rax
    mov dword [rdi + BI_FIRMWARE], BOOT_FIRMWARE_UEFI
    mov rax, [rel system_table]
    mov [rdi + BI_EFI_SYSTEM], rax
    mov eax, KERNEL_LOAD
    jmp rax

halt:
    hlt
    jmp halt

-- Prints the message at rsi unless ExitBootServices was called, waits 5 s and returns EFI_LOAD_ERROR to the firmware.
fail:
    mov rsp, [rel saved_rsp]
    cmp byte [rel exit_called], 0
    jne .quiet
    call print
    mov ecx, STALL_US
    call [r15 + BS_Stall]
.quiet:
    mov rax, EFI_LOAD_ERROR
    add rsp, 56
    pop r15
    pop r14
    pop r13
    pop r12
    pop rdi
    pop rsi
    pop rbp
    pop rbx
    ret

-- Prints the zero-terminated ASCII text at rsi on ConOut.
print:
    sub rsp, 40
    lea rdi, [rel text_buf]
    xor ecx, ecx
.next:
    movzx eax, byte [rsi]
    test eax, eax
    jz .done
    cmp ecx, TEXT_MAX
    jae .done
    mov [rdi + rcx*2], ax
    inc rsi
    inc ecx
    jmp .next
.done:
    mov word [rdi + rcx*2], 0
    mov rcx, [rel con_out]
    test rcx, rcx
    jz .out
    mov rdx, rdi
    call [rcx + TEXT_OutputString]
.out:
    add rsp, 40
    ret

-- Fails unless [rax, rdx) lies outside the kernel's memory.
check_free:
    mov rcx, [rel kernel_memory]
    add rcx, KERNEL_LOAD
    cmp rax, rcx
    jae .ok
    cmp rdx, KERNEL_LOAD
    jbe .ok
    lea rsi, [rel msg_area]
    jmp fail
.ok:
    ret

-- Lists the GOP modes that are BGRX within 640x480 to 4096x2400 in the BootInfo, sets the one screen_pref names, else the largest of them (widest, then tallest), keeps the current one when that fails, and fills the BootInfo's framebuffer fields.
setup_gop:
    sub rsp, 40
    lea rcx, [rel gop_guid]
    xor edx, edx
    lea r8, [rel gop]
    call [r15 + BS_LocateProtocol]
    test rax, rax
    jnz .none
    mov rbx, [rel gop]
    mov r12, [rbx + GOP_Mode]
    test r12, r12
    jz .none
    -- r14d is the best mode so far, [rsp + 32] its width << 16 | height, all ones once screen_pref's mode was found.
    mov r14d, 0xFFFFFFFF
    mov dword [rsp + 32], 0
    xor r13d, r13d
.mode:
    mov r12, [rbx + GOP_Mode]
    cmp r13d, [r12 + MODE_MaxMode]
    jae .chosen
    mov rcx, rbx
    mov edx, r13d
    lea r8, [rel gop_info_size]
    lea r9, [rel gop_info]
    call [rbx + GOP_QueryMode]
    test rax, rax
    jnz .skip
    mov rsi, [rel gop_info]
    call mode_fits
    test eax, eax
    jz .skip
    mov eax, [rsi + INFO_HorizontalResolution]
    shl eax, 16
    or eax, [rsi + INFO_VerticalResolution]
    mov rdi, [rel block]
    mov ecx, [rdi + BI_MODE_COUNT]
    cmp ecx, BI_MODES_MAX
    jae .compare
    mov [rdi + rcx * 4 + BI_MODES], eax
    inc ecx
    mov [rdi + BI_MODE_COUNT], ecx
.compare:
    cmp eax, [rel screen_pref]
    jne .largest
    mov r14d, r13d
    mov dword [rsp + 32], 0xFFFFFFFF
    jmp .skip
.largest:
    cmp eax, [rsp + 32]
    jbe .skip
    mov [rsp + 32], eax
    mov r14d, r13d
.skip:
    inc r13d
    jmp .mode
.chosen:
    mov r12, [rbx + GOP_Mode]
    mov edx, r14d
    cmp edx, 0xFFFFFFFF
    je .current
    cmp edx, [r12 + MODE_Mode]
    je .use
    mov rcx, rbx
    call [rbx + GOP_SetMode]
    test rax, rax
    jz .use
.current:
    mov r12, [rbx + GOP_Mode]
    mov rsi, [r12 + MODE_Info]
    call mode_fits
    test eax, eax
    jz .none
.use:
    mov r12, [rbx + GOP_Mode]
    mov rsi, [r12 + MODE_Info]
    mov rdi, [rel block]
    mov rax, [r12 + MODE_FrameBufferBase]
    mov [rdi + BI_FB_ADDR], rax
    mov eax, [rsi + INFO_PixelsPerScanLine]
    shl eax, 2
    mov [rdi + BI_FB_PITCH], eax
    mov eax, [rsi + INFO_HorizontalResolution]
    mov [rdi + BI_FB_WIDTH], eax
    mov eax, [rsi + INFO_VerticalResolution]
    mov [rdi + BI_FB_HEIGHT], eax
    mov dword [rdi + BI_FB_BPP], 32
.none:
    add rsp, 40
    ret

-- eax = 1 when the mode information at rsi is BGRX within 640x480 to 4096x2400, else 0.
mode_fits:
    xor eax, eax
    test rsi, rsi
    jz .no
    cmp dword [rsi + INFO_PixelFormat], PixelBlueGreenRedReserved8BitPerColor
    jne .no
    mov ecx, [rsi + INFO_HorizontalResolution]
    cmp ecx, 640
    jb .no
    cmp ecx, 4096
    ja .no
    mov ecx, [rsi + INFO_VerticalResolution]
    cmp ecx, 480
    jb .no
    cmp ecx, 2400
    ja .no
    mov eax, 1
.no:
    ret

-- Stores the ACPI 2.0 table of the configuration table in BootInfo.rsdp, else the ACPI 1.0 one.
find_rsdp:
    mov rdx, [rel system_table]
    mov rcx, [rdx + ST_NumberOfTableEntries]
    mov rsi, [rdx + ST_ConfigurationTable]
    lea r8, [rel acpi20_guid]
    call config_scan
    test rax, rax
    jnz .store
    lea r8, [rel acpi10_guid]
    call config_scan
.store:
    mov rdi, [rel block]
    mov [rdi + BI_RSDP], rax
    ret

-- rax = VendorTable of the first of rcx entries at rsi whose GUID equals the one at r8, else 0.
config_scan:
    mov r9, rsi
    mov r10, rcx
.next:
    test r10, r10
    jz .none
    mov rax, [r9]
    cmp rax, [r8]
    jne .skip
    mov rax, [r9 + 8]
    cmp rax, [r8 + 8]
    jne .skip
    mov rax, [r9 + CT_VendorTable]
    ret
.skip:
    add r9, CT_SIZE
    dec r10
    jmp .next
.none:
    xor eax, eax
    ret

-- Stores the GPT partition GUID of the partition this image was loaded from in the BootInfo, when the firmware's device path names one.
find_boot_part:
    sub rsp, 40
    mov rcx, [rel image_handle]
    lea rdx, [rel loaded_image_guid]
    lea r8, [rel loaded_image]
    call [r15 + BS_HandleProtocol]
    test rax, rax
    jnz .none
    mov rax, [rel loaded_image]
    mov rcx, [rax + LI_DeviceHandle]
    test rcx, rcx
    jz .none
    lea rdx, [rel device_path_guid]
    lea r8, [rel device_path]
    call [r15 + BS_HandleProtocol]
    test rax, rax
    jnz .none
    mov rsi, [rel device_path]
    mov ecx, DP_NODES_MAX
.node:
    test rsi, rsi
    jz .none
    movzx eax, byte [rsi]
    cmp eax, DP_END
    je .none
    cmp eax, DP_MEDIA
    jne .next
    cmp byte [rsi + 1], DP_HARD_DRIVE
    jne .next
    cmp byte [rsi + HD_SignatureType], HD_SIGNATURE_GUID
    jne .next
    add rsi, HD_Signature
    mov rdi, [rel block]
    add rdi, BI_BOOT_GUID
    mov ecx, 16
    rep movsb
    mov rdi, [rel block]
    mov dword [rdi + BI_BOOT_MATCH], BOOT_MATCH_PART
    jmp .none
.next:
    movzx eax, word [rsi + 2]
    cmp eax, 4
    jb .none
    add rsi, rax
    dec ecx
    jnz .node
.none:
    add rsp, 40
    ret

-- Lists the loaders of other systems on this loader's ESP; without one it returns at once, else it shows a menu that starts TamXOs after the seconds of menu_secs and any other entry through LoadImage and StartImage, and returns only for TamXOs.
boot_menu:
    sub rsp, 40
    mov rax, [rel system_table]
    mov rax, [rax + ST_ConIn]
    mov [rel con_in], rax
    call menu_scan
    cmp qword [rel menu_n], 1
    jbe .out
    mov qword [rel menu_sel], 0
    mov eax, [rel menu_secs]
    test eax, eax
    jz .default
    cmp eax, MENU_SECS_MAX
    jbe .secs
.default:
    mov eax, MENU_SECS_DEFAULT
.secs:
    mov ecx, MENU_STEPS_PER_S
    mul ecx
    mov [rel menu_steps], eax
    mov byte [rel menu_timed], 1
.draw:
    call menu_draw
.poll:
    mov rcx, [rel con_in]
    test rcx, rcx
    jz .tick
    lea rdx, [rel key_scan]
    call [rcx + TEXT_IN_ReadKeyStroke]
    test rax, rax
    jz .key
.tick:
    cmp byte [rel menu_timed], 0
    je .sleep
    dec dword [rel menu_steps]
    jz .start
    mov eax, [rel menu_steps]
    xor edx, edx
    mov ecx, MENU_STEPS_PER_S
    div ecx
    test edx, edx
    jnz .sleep
    call menu_draw
.sleep:
    mov ecx, MENU_STEP_US
    call [r15 + BS_Stall]
    jmp .poll
.key:
    mov byte [rel menu_timed], 0
    movzx eax, word [rel key_scan]
    cmp eax, SCAN_UP
    jne .down
    mov rax, [rel menu_sel]
    test rax, rax
    jz .draw
    dec rax
    mov [rel menu_sel], rax
    jmp .draw
.down:
    cmp eax, SCAN_DOWN
    jne .char
    mov rax, [rel menu_sel]
    inc rax
    cmp rax, [rel menu_n]
    jae .draw
    mov [rel menu_sel], rax
    jmp .draw
.char:
    movzx eax, word [rel key_char]
    cmp eax, 13
    je .start
    sub eax, 49
    cmp rax, [rel menu_n]
    jae .draw
    mov [rel menu_sel], rax
.start:
    mov rax, [rel menu_sel]
    test rax, rax
    jz .out
    call menu_chain
    mov byte [rel menu_timed], 0
    jmp .draw
.out:
    add rsp, 40
    ret

-- Makes TamXOs entry 0 and adds every known loader that opens on the ESP of this loader's device.
menu_scan:
    sub rsp, 56
    mov qword [rel menu_n], 1
    lea rax, [rel label_tamxos]
    mov [rel menu_label], rax
    mov rcx, [rel image_handle]
    lea rdx, [rel loaded_image_guid]
    lea r8, [rel loaded_image]
    call [r15 + BS_HandleProtocol]
    test rax, rax
    jnz .done
    mov rax, [rel loaded_image]
    mov rcx, [rax + LI_DeviceHandle]
    mov [rel menu_device], rcx
    test rcx, rcx
    jz .done
    lea rdx, [rel sfs_guid]
    lea r8, [rel sfs]
    call [r15 + BS_HandleProtocol]
    test rax, rax
    jnz .done
    mov rcx, [rel sfs]
    lea rdx, [rel root_dir]
    call [rcx + SFS_OpenVolume]
    test rax, rax
    jnz .done
    lea rsi, [rel path_windows]
    lea rdx, [rel label_windows]
    call menu_try
    lea rsi, [rel path_debian]
    lea rdx, [rel label_debian]
    call menu_try
    lea rsi, [rel path_ubuntu]
    lea rdx, [rel label_ubuntu]
    call menu_try
    lea rsi, [rel path_fedora]
    lea rdx, [rel label_fedora]
    call menu_try
    mov rcx, [rel root_dir]
    call [rcx + FILE_Close]
.done:
    add rsp, 56
    ret

-- Adds the entry labelled rdx when the file at the path rsi opens on the ESP.
menu_try:
    sub rsp, 56
    mov rbx, rsi
    mov r12, rdx
    lea rdi, [rel text_buf]
    call utf16_path
    mov rcx, [rel root_dir]
    lea rdx, [rel file_handle]
    lea r8, [rel text_buf]
    mov r9d, FILE_MODE_READ
    mov qword [rsp + 32], 0
    call [rcx + FILE_Open]
    test rax, rax
    jnz .out
    mov rcx, [rel file_handle]
    call [rcx + FILE_Close]
    mov rax, [rel menu_n]
    cmp rax, MENU_MAX
    jae .out
    lea rdx, [rel menu_label]
    mov [rdx + rax * 8], r12
    lea rdx, [rel menu_path]
    mov [rdx + rax * 8], rbx
    inc rax
    mov [rel menu_n], rax
.out:
    add rsp, 56
    ret

-- Copies the ASCII path at rsi to rdi as UTF-16 with every slash a backslash and a closing zero; rcx is its length in characters.
utf16_path:
    xor ecx, ecx
.next:
    movzx eax, byte [rsi + rcx]
    cmp eax, 47
    jne .put
    mov eax, 92
.put:
    mov [rdi + rcx * 2], ax
    test eax, eax
    jz .done
    inc ecx
    jmp .next
.done:
    ret

-- Clears the screen and draws the entries with the selection, then the countdown or the keys.
menu_draw:
    sub rsp, 40
    mov rcx, [rel con_out]
    test rcx, rcx
    jz .out
    call [rcx + TEXT_ClearScreen]
    lea rsi, [rel msg_menu]
    call print
    xor ebx, ebx
.row:
    cmp rbx, [rel menu_n]
    jae .tail
    lea rsi, [rel msg_mark]
    cmp rbx, [rel menu_sel]
    je .marked
    lea rsi, [rel msg_blank]
.marked:
    call print
    mov eax, ebx
    add eax, 49
    mov [rel digit], al
    lea rsi, [rel digit]
    call print
    lea rsi, [rel msg_gap]
    call print
    lea rdx, [rel menu_label]
    mov rsi, [rdx + rbx * 8]
    call print
    lea rsi, [rel msg_crlf]
    call print
    inc rbx
    jmp .row
.tail:
    cmp byte [rel menu_timed], 0
    je .keys
    lea rsi, [rel msg_count]
    call print
    mov eax, [rel menu_steps]
    add eax, MENU_STEPS_PER_S - 1
    xor edx, edx
    mov ecx, MENU_STEPS_PER_S
    div ecx
    xor edx, edx
    mov ecx, 10
    div ecx
    lea rsi, [rel count_text]
    test eax, eax
    jz .ones
    add eax, 48
    mov [rsi], al
    inc rsi
.ones:
    add edx, 48
    mov [rsi], dl
    mov byte [rsi + 1], 0
    lea rsi, [rel count_text]
    call print
    lea rsi, [rel msg_count_end]
    call print
    jmp .out
.keys:
    lea rsi, [rel msg_keys]
    call print
.out:
    add rsp, 40
    ret

-- Starts the loader of entry rax: the ESP's device path with the file's node, LoadImage, StartImage; returns when it fails or its program returns.
menu_chain:
    sub rsp, 72
    lea rdx, [rel menu_path]
    mov rbx, [rdx + rax * 8]
    mov qword [rel dp_buf], 0
    mov rcx, [rel menu_device]
    lea rdx, [rel device_path_guid]
    lea r8, [rel device_path]
    call [r15 + BS_HandleProtocol]
    test rax, rax
    jnz .fail
    mov ecx, EfiLoaderData
    mov edx, DP_BUF_SIZE
    lea r8, [rel dp_buf]
    call [r15 + BS_AllocatePool]
    test rax, rax
    jnz .fail
    mov rsi, [rel device_path]
    mov rdi, [rel dp_buf]
    mov r13, DP_NODES_ROOM
.copy:
    movzx eax, byte [rsi]
    cmp eax, DP_END
    je .file
    movzx ecx, word [rsi + 2]
    cmp ecx, 4
    jb .fail
    cmp rcx, r13
    ja .fail
    sub r13, rcx
    rep movsb
    jmp .copy
.file:
    mov r13, rdi
    mov byte [r13], DP_MEDIA
    mov byte [r13 + 1], DP_FILE_PATH
    lea rdi, [r13 + 4]
    mov rsi, rbx
    call utf16_path
    mov eax, ecx
    add eax, eax
    add eax, 6
    mov [r13 + 2], ax
    add r13, rax
    mov dword [r13], DP_END_NODE
    xor ecx, ecx
    mov rdx, [rel image_handle]
    mov r8, [rel dp_buf]
    xor r9d, r9d
    mov qword [rsp + 32], 0
    lea rax, [rel child_image]
    mov [rsp + 40], rax
    call [r15 + BS_LoadImage]
    test rax, rax
    jnz .fail
    mov rcx, [rel con_out]
    call [rcx + TEXT_ClearScreen]
    mov rcx, [rel child_image]
    xor edx, edx
    xor r8d, r8d
    call [r15 + BS_StartImage]
    jmp .free
.fail:
    lea rsi, [rel msg_chain]
    call print
    mov ecx, MENU_FAIL_US
    call [r15 + BS_Stall]
.free:
    mov rcx, [rel dp_buf]
    test rcx, rcx
    jz .out
    call [r15 + BS_FreePool]
.out:
    add rsp, 72
    ret

-- Identity map of the first 4 GiB with 2 MiB pages in the block, as stage 2 builds it.
build_tables:
    mov rbx, [rel block]
    lea rax, [rbx + BLOCK_PDPT]
    or rax, 3
    mov [rbx + BLOCK_PML4], rax
    lea rdi, [rbx + BLOCK_PDPT]
    lea rax, [rbx + BLOCK_PD]
    or rax, 3
    mov ecx, 4
.pdpt:
    mov [rdi], rax
    add rax, 0x1000
    add rdi, 8
    dec ecx
    jnz .pdpt
    lea rdi, [rbx + BLOCK_PD]
    mov eax, 0x83
    mov ecx, 2048
.pd:
    mov [rdi], rax
    add rax, 0x200000
    add rdi, 8
    dec ecx
    jnz .pd
    ret

-- eax = 1 when the map covers the kernel's memory with types of KERNEL_OK_TYPES (efimap_covers), else 0.
covers:
    mov r8, KERNEL_LOAD
    mov r9, [rel kernel_memory]
    add r9, r8
.outer:
    cmp r8, r9
    jae .yes
    xor r10d, r10d
    mov rsi, [rel map_buf]
    mov r11, [rel map_size]
.inner:
    cmp r11, [rel desc_size]
    jb .scanned
    mov eax, [rsi + MD_Type]
    cmp eax, EFI_MAX_TYPE
    ja .skip
    mov ecx, eax
    mov edx, KERNEL_OK_TYPES
    shr edx, cl
    test edx, 1
    jz .skip
    mov rax, [rsi + MD_PhysicalStart]
    cmp rax, r8
    ja .skip
    mov rdx, [rsi + MD_NumberOfPages]
    shl rdx, 12
    add rdx, rax
    cmp r8, rdx
    jae .skip
    mov r10, rdx
.skip:
    add rsi, [rel desc_size]
    sub r11, [rel desc_size]
    jmp .inner
.scanned:
    test r10, r10
    jz .no
    mov r8, r10
    jmp .outer
.yes:
    mov eax, 1
    ret
.no:
    xor eax, eax
    ret

-- eax = the E820 kind of the UEFI memory type in eax (efimap_kind).
efi_kind:
    cmp eax, EfiACPIReclaimMemory
    je .acpi
    cmp eax, EfiACPIMemoryNVS
    je .nvs
    cmp eax, EFI_MAX_TYPE
    ja .reserved
    mov ecx, eax
    mov edx, USABLE_TYPES
    shr edx, cl
    test edx, 1
    jz .reserved
    mov eax, E820_USABLE
    ret
.acpi:
    mov eax, E820_ACPI
    ret
.nvs:
    mov eax, E820_NVS
    ret
.reserved:
    mov eax, E820_RESERVED
    ret

-- The map as E820 entries for the BootInfo: clipped around the kernel and the block, sorted and merged in place, which map_addr then points at (efimap_convert).
convert:
    mov eax, KERNEL_LOAD
    mov rdx, [rel kernel_memory]
    add rdx, rax
    mov r8, [rel block]
    lea r9, [r8 + BLOCK_BYTES]
    cmp r8, rax
    jae .sorted
    xchg rax, r8
    xchg rdx, r9
.sorted:
    mov [rel res_a0], rax
    mov [rel res_a1], rdx
    mov [rel res_b0], r8
    mov [rel res_b1], r9
    mov rdi, [rel map_buf]
    add rdi, [rel work_off]
    xor ebx, ebx
    mov rsi, [rel map_buf]
    mov r12, [rel map_size]
.desc:
    cmp r12, [rel desc_size]
    jb .descs_done
    mov eax, [rsi + MD_Type]
    call efi_kind
    mov r13d, eax
    mov r14, [rsi + MD_PhysicalStart]
    mov r11, [rsi + MD_NumberOfPages]
    shl r11, 12
    add r11, r14
    mov rax, [rel res_a1]
    cmp rax, r14
    jbe .second
    mov rax, [rel res_a0]
    cmp rax, r11
    jae .second
    mov r8, r14
    mov r9, [rel res_a0]
    mov r10d, r13d
    call push_entry
    mov r14, [rel res_a1]
.second:
    mov rax, [rel res_b1]
    cmp rax, r14
    jbe .rest
    mov rax, [rel res_b0]
    cmp rax, r11
    jae .rest
    mov r8, r14
    mov r9, [rel res_b0]
    mov r10d, r13d
    call push_entry
    mov r14, [rel res_b1]
.rest:
    mov r8, r14
    mov r9, r11
    mov r10d, r13d
    call push_entry
    add rsi, [rel desc_size]
    sub r12, [rel desc_size]
    jmp .desc
.descs_done:
    mov r8, [rel res_a0]
    mov r9, [rel res_a1]
    mov r10d, E820_RESERVED
    call push_entry
    mov r8, [rel res_b0]
    mov r9, [rel res_b1]
    mov r10d, E820_RESERVED
    call push_entry
    call sort_entries
    call merge_entries
    mov rdx, [rel block]
    mov [rdx + BI_MAP_ADDR], rdi
    mov [rdx + BI_MAP_COUNT], rbx
    ret

-- Appends [r8, r9) of kind r10d to the work entries at rdi (count rbx) when it is not empty and there is room.
push_entry:
    cmp r8, r9
    jae .no
    cmp rbx, [rel work_cap]
    jae .no
    imul rax, rbx, E820_SIZE
    mov [rdi + rax], r8
    mov rcx, r9
    sub rcx, r8
    mov [rdi + rax + 8], rcx
    mov [rdi + rax + 16], r10d
    mov dword [rdi + rax + 20], 1
    inc rbx
.no:
    ret

-- Insertion sort of the rbx entries at rdi by base.
sort_entries:
    mov r11d, 1
.outer:
    cmp r11, rbx
    jae .done
    imul rax, r11, E820_SIZE
    mov r8, [rdi + rax]
    mov r9, [rdi + rax + 8]
    mov r10, [rdi + rax + 16]
    mov rcx, r11
.inner:
    test rcx, rcx
    jz .place
    imul rax, rcx, E820_SIZE
    mov rdx, [rdi + rax - 24]
    cmp rdx, r8
    jbe .place
    mov [rdi + rax], rdx
    mov rdx, [rdi + rax - 16]
    mov [rdi + rax + 8], rdx
    mov rdx, [rdi + rax - 8]
    mov [rdi + rax + 16], rdx
    dec rcx
    jmp .inner
.place:
    imul rax, rcx, E820_SIZE
    mov [rdi + rax], r8
    mov [rdi + rax + 8], r9
    mov [rdi + rax + 16], r10
    inc r11
    jmp .outer
.done:
    ret

-- Joins touching entries of the same kind among the rbx entries at rdi; rbx becomes the new count.
merge_entries:
    xor r8d, r8d
    xor r9d, r9d
.loop:
    cmp r9, rbx
    jae .done
    imul rax, r9, E820_SIZE
    test r8, r8
    jz .copy
    imul rcx, r8, E820_SIZE
    mov edx, [rdi + rcx - 8]
    cmp edx, [rdi + rax + 16]
    jne .copy
    mov rdx, [rdi + rcx - 24]
    add rdx, [rdi + rcx - 16]
    cmp rdx, [rdi + rax]
    jne .copy
    mov rdx, [rdi + rax + 8]
    add [rdi + rcx - 16], rdx
    jmp .next
.copy:
    imul rcx, r8, E820_SIZE
    mov rdx, [rdi + rax]
    mov [rdi + rcx], rdx
    mov rdx, [rdi + rax + 8]
    mov [rdi + rcx + 8], rdx
    mov rdx, [rdi + rax + 16]
    mov [rdi + rcx + 16], rdx
    inc r8
.next:
    inc r9
    jmp .loop
.done:
    mov rbx, r8
    ret

align 8
-- Patched by the PE writer: the kernel blob's offset from the section start, its length, and the bytes from 1 MiB to its end of bss and stack.
kernel_offset:  dq 0
kernel_size:    dq 0
kernel_memory:  dq 0

image_handle:   dq 0
system_table:   dq 0
con_out:        dq 0
saved_rsp:      dq 0
kernel_addr:    dq 0
block:          dq 0
gop:            dq 0
gop_info_size:  dq 0
gop_info:       dq 0
-- The mode screen chose for the next boot as width << 16 | height, 0 for the largest; the kernel finds the field by its tag.
screen_tag:     db "TXSM"
screen_pref:    dd 0
-- The seconds the boot menu counts down, 1 to 60; bootmenu in the kernel finds the field by its tag.
menu_tag:       db "TXBM"
menu_secs:      dd MENU_SECS_DEFAULT
loaded_image:   dq 0
device_path:    dq 0
map_buf:        dq 0
map_pages:      dq 0
map_cap:        dq 0
map_size:       dq 0
map_key:        dq 0
desc_size:      dq 0
desc_version:   dq 0
work_off:       dq 0
work_cap:       dq 0
res_a0:         dq 0
res_a1:         dq 0
res_b0:         dq 0
res_b1:         dq 0
exit_tries:     db 0
exit_called:    db 0

align 8
con_in:         dq 0
menu_n:         dq 0
menu_sel:       dq 0
menu_device:    dq 0
sfs:            dq 0
root_dir:       dq 0
file_handle:    dq 0
child_image:    dq 0
dp_buf:         dq 0
menu_label:     times MENU_MAX dq 0
menu_path:      times MENU_MAX dq 0
menu_steps:     dd 0
-- EFI_INPUT_KEY: the scan code, then the character.
key_scan:       dw 0
key_char:       dw 0
menu_timed:     db 0
digit:          db 0, 0
count_text:     db 0, 0, 0

align 8
gop_guid:
    dd 0x9042A9DE
    dw 0x23DC, 0x4A38
    db 0x96, 0xFB, 0x7A, 0xDE, 0xD0, 0x80, 0x51, 0x6A
acpi20_guid:
    dd 0x8868E871
    dw 0xE4F1, 0x11D3
    db 0xBC, 0x22, 0x00, 0x80, 0xC7, 0x3C, 0x88, 0x81
acpi10_guid:
    dd 0xEB9D2D30
    dw 0x2D88, 0x11D3
    db 0x9A, 0x16, 0x00, 0x90, 0x27, 0x3F, 0xC1, 0x4D

loaded_image_guid:
    dd 0x5B1B31A1
    dw 0x9562, 0x11D2
    db 0x8E, 0x3F, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B
device_path_guid:
    dd 0x09576E91
    dw 0x6D3F, 0x11D2
    db 0x8E, 0x39, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B
sfs_guid:
    dd 0x964E5B22
    dw 0x6459, 0x11D2
    db 0x8E, 0x39, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B

msg_hello:     db "TamXOs loader", 13, 10, 0
msg_paging:    db "TamXOs loader: 5-level paging is not supported", 13, 10, 0
msg_no_kernel: db "TamXOs loader: no kernel in this image", 13, 10, 0
msg_memory:    db "TamXOs loader: no memory for the loader", 13, 10, 0
msg_area:      db "TamXOs loader: the memory from 1 MiB for the kernel is not free", 13, 10, 0
msg_high:      db "TamXOs loader: loaded above 4 GiB", 13, 10, 0
msg_chain:     db "TamXOs loader: that system did not start", 13, 10, 0
msg_menu:      db "TamXOs boot menu", 13, 10, 13, 10, 0
msg_mark:      db " > ", 0
msg_blank:     db "   ", 0
msg_gap:       db "  ", 0
msg_crlf:      db 13, 10, 0
msg_count:     db 13, 10, "TamXOs starts in ", 0
msg_count_end: db " s; arrows, a digit or Enter choose", 13, 10, 0
msg_keys:      db 13, 10, "Arrows, a digit or Enter choose", 13, 10, 0

-- The entries: the labels, and each loader's path on the ESP with slashes for backslashes.
label_tamxos:  db "TamXOs", 0
label_windows: db "Windows", 0
label_debian:  db "Debian", 0
label_ubuntu:  db "Ubuntu", 0
label_fedora:  db "Fedora", 0
path_windows:  db "/EFI/Microsoft/Boot/bootmgfw.efi", 0
path_debian:   db "/EFI/debian/grubx64.efi", 0
path_ubuntu:   db "/EFI/ubuntu/grubx64.efi", 0
path_fedora:   db "/EFI/fedora/grubx64.efi", 0

align 2
text_buf:
    times TEXT_MAX + 1 dw 0

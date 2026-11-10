# The code the PE link synthesizes, as assembler source: the reference
# the synthesized bytes, relocations and unwind data are compared
# against. `gen.sh` assembles it into crt.obj with llvm-mc.
	.intel_syntax noprefix
	.text

# rax: bytes the caller is about to allocate below its rsp. Touches each
# page from the caller's rsp down, one page at a time, so the guard page
# below the committed stack moves down in order. Changes r10, r11 and
# the flags only.
	.globl	__chkstk
__chkstk:
	lea	r10, [rsp + 8]
	mov	r11, rax
.Lchk_page:
	cmp	r11, 0x1000
	jb	.Lchk_last
	sub	r10, 0x1000
	test	qword ptr [r10], r10
	sub	r11, 0x1000
	jmp	.Lchk_page
.Lchk_last:
	sub	r10, r11
	test	qword ptr [r10], r10
	ret

# roundsd is SSE4.1: every x86-64 target assumes x86-64-v2, as the
# code generator does when it emits popcnt.
	.globl	floor
floor:
	roundsd	xmm0, xmm0, 9
	ret

	.globl	ceil
ceil:
	roundsd	xmm0, xmm0, 10
	ret

	.globl	trunc
trunc:
	roundsd	xmm0, xmm0, 11
	ret

# Half-way cases away from zero: trunc(x), plus copysign(1, x) when
# |x - trunc(x)| >= 0.5 (exact: the difference of a double and its
# integral part is representable). NaN and infinities compare unordered
# and keep trunc(x).
	.globl	round
round:
	roundsd	xmm1, xmm0, 11
	movapd	xmm2, xmm0
	subsd	xmm2, xmm1
	movabs	rax, 0x7fffffffffffffff
	movq	xmm3, rax
	andpd	xmm2, xmm3
	movabs	rax, 0x3fe0000000000000
	movq	xmm3, rax
	ucomisd	xmm2, xmm3
	jb	.Lround_done
	movabs	rax, 0x8000000000000000
	movq	xmm3, rax
	andpd	xmm3, xmm0
	movabs	rax, 0x3ff0000000000000
	movq	xmm2, rax
	orpd	xmm2, xmm3
	addsd	xmm1, xmm2
.Lround_done:
	movapd	xmm0, xmm1
	ret

	.globl	strlen
strlen:
	mov	rax, rcx
.Lstrlen_loop:
	cmp	byte ptr [rax], 0
	je	.Lstrlen_done
	inc	rax
	jmp	.Lstrlen_loop
.Lstrlen_done:
	sub	rax, rcx
	ret

	.globl	strncmp
strncmp:
	xor	eax, eax
.Lstrncmp_loop:
	test	r8, r8
	je	.Lstrncmp_done
	movzx	eax, byte ptr [rcx]
	movzx	r9d, byte ptr [rdx]
	sub	eax, r9d
	jne	.Lstrncmp_done
	test	r9d, r9d
	je	.Lstrncmp_done
	inc	rcx
	inc	rdx
	dec	r8
	jmp	.Lstrncmp_loop
.Lstrncmp_done:
	ret

	.globl	atexit
atexit:
	mov	eax, dword ptr [rip + __torajs_atexit_count]
	cmp	eax, 32
	jae	.Latexit_full
	lea	rdx, [rip + __torajs_atexit_fns]
	mov	qword ptr [rdx + 8*rax], rcx
	inc	eax
	mov	dword ptr [rip + __torajs_atexit_count], eax
	xor	eax, eax
	ret
.Latexit_full:
	mov	eax, -1
	ret

# Runs the atexit functions last-registered first, then ExitProcess.
# rbx holds the status across the calls, saved so that an unwinder
# walking through this frame restores the caller's.
	.globl	exit
	.def	exit; .scl 2; .type 32; .endef
	.seh_proc exit
exit:
	push	rbx
	.seh_pushreg rbx
	sub	rsp, 32
	.seh_stackalloc 32
	.seh_endprologue
	mov	ebx, ecx
.Lexit_loop:
	mov	eax, dword ptr [rip + __torajs_atexit_count]
	test	eax, eax
	je	.Lexit_done
	dec	eax
	mov	dword ptr [rip + __torajs_atexit_count], eax
	lea	rcx, [rip + __torajs_atexit_fns]
	call	qword ptr [rcx + 8*rax]
	jmp	.Lexit_loop
.Lexit_done:
	mov	ecx, ebx
	call	qword ptr [rip + __imp_ExitProcess]
	int3
	.seh_endproc

# fd 0, 1, 2 are the standard handles; a count past 32 bits writes what
# one WriteFile takes and returns that short count.
	.globl	write
	.def	write; .scl 2; .type 32; .endef
	.seh_proc write
write:
	sub	rsp, 56
	.seh_stackalloc 56
	.seh_endprologue
	mov	qword ptr [rsp + 72], rdx
	mov	eax, 0xffffffff
	cmp	r8, rax
	cmova	r8, rax
	mov	qword ptr [rsp + 80], r8
	cmp	ecx, 2
	ja	.Lwrite_fail
	neg	ecx
	sub	ecx, 10
	call	qword ptr [rip + __imp_GetStdHandle]
	mov	rcx, rax
	mov	rdx, qword ptr [rsp + 72]
	mov	r8, qword ptr [rsp + 80]
	lea	r9, [rsp + 40]
	mov	qword ptr [rsp + 32], 0
	call	qword ptr [rip + __imp_WriteFile]
	test	eax, eax
	je	.Lwrite_fail
	mov	eax, dword ptr [rsp + 40]
	add	rsp, 56
	ret
.Lwrite_fail:
	mov	rax, -1
	add	rsp, 56
	ret
	.seh_endproc

# rsi: r14 UTF-16 code units; leaves rsi at their UTF-8 bytes in a
# new block
	.macro	UTF8
	xor	eax, eax
	mov	qword ptr [rsp + 32], rax
	mov	qword ptr [rsp + 40], rax
	mov	qword ptr [rsp + 48], rax
	mov	qword ptr [rsp + 56], rax
	mov	ecx, 65001
	xor	edx, edx
	mov	r8, rsi
	mov	r9d, r14d
	call	qword ptr [rip + __imp_WideCharToMultiByte]
	mov	edi, eax
	mov	rcx, rbx
	xor	edx, edx
	mov	r8, rdi
	call	qword ptr [rip + __imp_HeapAlloc]
	mov	qword ptr [rsp + 32], rax
	mov	qword ptr [rsp + 40], rdi
	mov	rdi, rax
	mov	ecx, 65001
	xor	edx, edx
	mov	r8, rsi
	mov	r9d, r14d
	call	qword ptr [rip + __imp_WideCharToMultiByte]
	mov	rsi, rdi
	.endm

# The image's entry. Parses the command line as the MSVC CRT does
# (argv[0] up to an unquoted blank, quotes toggling; then 2n
# backslashes and a quote are n backslashes and a toggle, 2n+1 and a
# quote are n and a literal quote, `""` inside quotes is a literal
# quote), converts it and the environment block to UTF-8 with
# WideCharToMultiByte, runs the .CRT$XI* initializers (a nonzero
# return exits with 255) and the .CRT$XC* constructors, calls
# main(argc, argv, envp) and leaves through exit with its result.
# Entries of the environment that start with `=` (the current
# directory of each drive, `=C:=C:\dir`) are not variables and are left
# out of envp, as the UCRT leaves them out. Everything it allocates
# lives until the process ends. The non-volatile registers below are
# saved, with unwind codes, so the frame unwinds like any other.
#   rbx  process heap        r12  argc
#   rsi  source cursor       r13  in_quotes, then envp
#   rdi  output cursor       r14  wide length
#   r15  wide buffer, then argv
	.globl	mainCRTStartup
	.def	mainCRTStartup; .scl 2; .type 32; .endef
	.seh_proc mainCRTStartup
mainCRTStartup:
	push	rbx
	.seh_pushreg rbx
	push	rsi
	.seh_pushreg rsi
	push	rdi
	.seh_pushreg rdi
	push	r12
	.seh_pushreg r12
	push	r13
	.seh_pushreg r13
	push	r14
	.seh_pushreg r14
	push	r15
	.seh_pushreg r15
	sub	rsp, 64
	.seh_stackalloc 64
	.seh_endprologue
	call	qword ptr [rip + __imp_GetProcessHeap]
	mov	rbx, rax
	call	qword ptr [rip + __imp_GetCommandLineW]
	mov	rsi, rax
	xor	r12d, r12d
.Lcmd_len:
	cmp	word ptr [rsi + 2*r12], 0
	lea	r12, [r12 + 1]
	jne	.Lcmd_len
	# the parsed copy is at most twice the line: one NUL per argument
	mov	rcx, rbx
	xor	edx, edx
	mov	r8, r12
	shl	r8, 2
	call	qword ptr [rip + __imp_HeapAlloc]
	mov	rdi, rax
	mov	r15, rax
	xor	r13d, r13d
.Lname:
	movzx	eax, word ptr [rsi]
	cmp	eax, 34
	jne	.Lname_char
	xor	r13d, 1
	add	rsi, 2
	jmp	.Lname
.Lname_char:
	test	eax, eax
	je	.Lname_end
	test	r13d, r13d
	jne	.Lname_put
	cmp	eax, 32
	je	.Lname_end
	cmp	eax, 9
	je	.Lname_end
.Lname_put:
	mov	word ptr [rdi], ax
	add	rdi, 2
	add	rsi, 2
	jmp	.Lname
.Lname_end:
	mov	word ptr [rdi], 0
	add	rdi, 2
	mov	r12d, 1
	xor	r13d, r13d
.Lskip:
	movzx	eax, word ptr [rsi]
	cmp	eax, 32
	je	.Lskip_next
	cmp	eax, 9
	jne	.Lskip_done
.Lskip_next:
	add	rsi, 2
	jmp	.Lskip
.Lskip_done:
	test	eax, eax
	je	.Largs_done
	inc	r12d
.Lchar:
	xor	ecx, ecx
.Lbs:
	movzx	eax, word ptr [rsi]
	cmp	eax, 92
	jne	.Lbs_done
	inc	ecx
	add	rsi, 2
	jmp	.Lbs
.Lbs_done:
	mov	edx, 1
	cmp	eax, 34
	jne	.Lbs_put
	test	ecx, 1
	jne	.Lbs_half
	test	r13d, r13d
	je	.Ltoggle
	cmp	word ptr [rsi + 2], 34
	jne	.Ltoggle
	add	rsi, 2
	jmp	.Lbs_half
.Ltoggle:
	xor	edx, edx
	xor	r13d, 1
.Lbs_half:
	shr	ecx, 1
.Lbs_put:
	test	ecx, ecx
	je	.Lbs_out
	mov	word ptr [rdi], 92
	add	rdi, 2
	dec	ecx
	jmp	.Lbs_put
.Lbs_out:
	movzx	eax, word ptr [rsi]
	test	eax, eax
	je	.Larg_end
	test	r13d, r13d
	jne	.Lcopy
	cmp	eax, 32
	je	.Larg_end
	cmp	eax, 9
	je	.Larg_end
.Lcopy:
	test	edx, edx
	je	.Lnext
	mov	word ptr [rdi], ax
	add	rdi, 2
.Lnext:
	add	rsi, 2
	jmp	.Lchar
.Larg_end:
	mov	word ptr [rdi], 0
	add	rdi, 2
	jmp	.Lskip
.Largs_done:
	mov	r14, rdi
	sub	r14, r15
	shr	r14, 1
	mov	rsi, r15
	UTF8
	lea	r8, [8*r12 + 8]
	mov	rcx, rbx
	xor	edx, edx
	call	qword ptr [rip + __imp_HeapAlloc]
	mov	r15, rax
	xor	ecx, ecx
.Largv:
	mov	qword ptr [r15 + 8*rcx], rsi
.Largv_str:
	cmp	byte ptr [rsi], 0
	lea	rsi, [rsi + 1]
	jne	.Largv_str
	inc	ecx
	cmp	ecx, r12d
	jb	.Largv
	mov	qword ptr [r15 + 8*rcx], 0
	call	qword ptr [rip + __imp_GetEnvironmentStringsW]
	mov	rsi, rax
	mov	rdi, rax
.Lenv_len:
	cmp	word ptr [rdi], 0
	je	.Lenv_end
.Lenv_str:
	add	rdi, 2
	cmp	word ptr [rdi - 2], 0
	jne	.Lenv_str
	jmp	.Lenv_len
.Lenv_end:
	lea	r14, [rdi + 2]
	sub	r14, rsi
	shr	r14, 1
	UTF8
	# at most one entry per two characters, and the null
	lea	r8, [4*r14 + 8]
	mov	rcx, rbx
	xor	edx, edx
	call	qword ptr [rip + __imp_HeapAlloc]
	mov	r13, rax
	mov	rdi, rax
.Lenvp:
	cmp	byte ptr [rsi], 0
	je	.Lenvp_done
	cmp	byte ptr [rsi], 61
	je	.Lenvp_str
	mov	qword ptr [rdi], rsi
	add	rdi, 8
.Lenvp_str:
	cmp	byte ptr [rsi], 0
	lea	rsi, [rsi + 1]
	jne	.Lenvp_str
	jmp	.Lenvp
.Lenvp_done:
	mov	qword ptr [rdi], 0
	lea	rsi, [rip + __xi_a]
	lea	rdi, [rip + __xi_z]
.Lxi:
	cmp	rsi, rdi
	jae	.Lxc_start
	mov	rax, qword ptr [rsi]
	add	rsi, 8
	test	rax, rax
	je	.Lxi
	call	rax
	test	eax, eax
	je	.Lxi
	mov	ecx, 255
	jmp	.Lexit
.Lxc_start:
	lea	rsi, [rip + __xc_a]
	lea	rdi, [rip + __xc_z]
.Lxc:
	cmp	rsi, rdi
	jae	.Lmain
	mov	rax, qword ptr [rsi]
	add	rsi, 8
	test	rax, rax
	je	.Lxc
	call	rax
	jmp	.Lxc
.Lmain:
	mov	ecx, r12d
	mov	rdx, r15
	mov	r8, r13
	call	main
	mov	ecx, eax
.Lexit:
	call	exit
	int3
	.seh_endproc

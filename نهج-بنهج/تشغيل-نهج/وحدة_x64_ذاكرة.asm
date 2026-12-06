; «مخزن» («استخدم ذاكرة»): قائمة بنفس الشكل ووسمها هو العرض: 20..23 = ط8..ط64، 24..27 = ص8..ص64، و28 محرّر.
; بتنضاف مع تعديلات «وح_اربط_المخزن» بس للبرنامج اللي بيستعمل المكتبة.
; القراءة (عدد، عنصر، لكل): منظر قائمة لنفس البيانات
bf_view:
cmp rdx 28
je bf_dead
mov rdx 5
ret
bf_dead:
lea rax [bf_s_dead]
jmp rt_fail
; «ضع»: rbx المخزن، r15 وسمه، rax:rdx القيمة، r8:r9 الموقع. الترتيب متل المحرك: محرّر، موقع، صحيح، وسع
bf_store:
cmp r15 28
je bf_dead
cmp r9 1
jne die_type
mov r10 r8
mov rcx [rbx]
call rt_bounds
cmp rdx 8
je bf_check_fit
cmp rdx 1
jne die_type
cmp r15 20
je bf_u8
cmp r15 21
je bf_u16
cmp r15 22
je bf_u32
cmp r15 23
je bf_u64
cmp r15 24
je bf_s8
cmp r15 25
je bf_s16
cmp r15 26
je bf_s32
jmp bf_write
bf_u8:
mov rcx 255
jmp bf_unsigned
bf_u16:
mov rcx 65535
jmp bf_unsigned
bf_u32:
mov rcx 4294967295
bf_unsigned:
cmp rax 0
jl bf_check_fit
cmp rax rcx
jg bf_check_fit
jmp bf_write
bf_u64:
cmp rax 0
jl bf_check_fit
jmp bf_write
bf_s8:
mov rcx 127
mov rdi -128
jmp bf_signed
bf_s16:
mov rcx 32767
mov rdi -32768
jmp bf_signed
bf_s32:
mov rcx 2147483647
mov rdi -2147483648
bf_signed:
cmp rax rdi
jl bf_check_fit
cmp rax rcx
jg bf_check_fit
bf_write:
shl r10 4
add r10 [rbx+16]
mov [r10] rax
mov [r10+8] rdx
ret
; فحص الأعداد الكبيرة ورسالة تجاوز العرض من دالة نهج.
bf_check_fit:
mov r8 r15
sub r8 19
mov r9 1
call bf_check_fit_call
jmp bf_write
bf_check_fit_call:
push r15
lea r15 [bf_fit_func]
jmp br_go

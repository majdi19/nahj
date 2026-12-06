; أوليّات «خام_*» و«wndproc» لمكتبة «نافذة» (العقد: «مكتبات/واجهات.md» §4 إلى §7).
; بيجمّعها المجمّع المكتوب بنهج («توليد_x64.nahj»)، وبتنضاف بس لما البرنامج فيه «استخدم نافذة».
; التقسيم متل «تشغيل_x64.asm»: اللي قبل علامة DATA شيفرة، واللي بعدها بيانات.
;
; الربط (ج1): الشيفرة بتنلحق بشيفرة التشغيل، والبيانات ببيانات التشغيل (الأفضل قبل سطر «res g_roots_begin 0»).
; الأوسمة الخارجية المطلوبة: die_type وdie_index وdie_mem وrt_die وrt_fail_path وg_path من «تشغيل_x64.asm»،
; وخانة استيراد باسم «iat_<الدالة>» لكل دالة بأسطر الاستيراد التالية (المولّد هو اللي بيبني الجدول):
;;IMPORT user32 BeginPaint EndPaint DefWindowProcW PostQuitMessage PostMessageW GetThreadDesktop GetUserObjectInformationW
;;IMPORT gdi32 BitBlt
;;IMPORT kernel32 GetProcessHeap HeapAlloc GetEnvironmentVariableW GetCurrentThreadId
; («iat_MultiByteToWideChar» من استيراد التشغيل الأساسي، ما بتتكرر.)
;
; اتفاقية «خام_*»: الوسيط 1 بـrax وrdx، والتاني r8 وr9، والتالت r10 وr11؛ الرجوع rax وrdx.
; ممنوع أي تعليق بآخر سطر: المجمّع بيقرا كل كلمة معامل.

; ---- خانات الحالة (0..31، برّا كومة نهج) ----
خام_حالة:
cmp rdx 1
jne die_type
cmp rax 32
jae die_index
shl rax 3
lea rcx [nv_slots]
mov rax [rcx+rax]
mov rdx 1
ret

خام_ضع_حالة:
cmp rdx 1
jne die_type
cmp r9 1
jne die_type
cmp rax 32
jae die_index
shl rax 3
lea rcx [nv_slots]
mov [rcx+rax] r8
jmp nv_void

nv_void:
mov rax 0
mov rdx 4
ret

; ---- ذاكرة خام (برّا كومة نهج: الجامع ما بيشوفها وما بيحرّرها) ----
خام_كتلة:
cmp rdx 1
jne die_type
test rax rax
js die_mem
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
mov [rsp+32] rax
calli iat_GetProcessHeap
mov rcx rax
; HEAP_ZERO_MEMORY
mov rdx 8
mov r8 [rsp+32]
calli iat_HeapAlloc
mov rsp rbp
pop rbp
test rax rax
je die_mem
mov rdx 1
ret

; عنوان + إزاحة + قيمة -> rax = العنوان النهائي
nv_three:
cmp r11 1
jne die_type
nv_two:
cmp rdx 1
jne die_type
cmp r9 1
jne die_type
add rax r8
ret

خام_اكتب8:
call nv_three
mov [rax] r10
jmp nv_void

خام_اكتب4:
call nv_three
; mov dword [rax] r10d
db 44 89 10
jmp nv_void

خام_اكتب2:
call nv_three
; mov word [rax] r10w
db 66 44 89 10
jmp nv_void

خام_اقرأ4:
call nv_two
; movsxd rax dword [rax]
db 48 63 00
mov rdx 1
ret

خام_اقرأ8:
call nv_two
mov rax [rax]
mov rdx 1
ret

; ---- نص نهج -> UTF-16 منتهي بصفر بمخزن ثابت (0 أو 1) ----
; أطول من 4095 بايت: بينقصّ على أول بايت حرف (مش 10xxxxxx). كل بايت UTF-8 بيعطي وحدة UTF-16 بالأكثر.
خام_نص_عريض:
cmp rdx 3
jne die_type
cmp r9 1
jne die_type
cmp r8 2
jae die_index
lea rbx [nv_wide0]
test r8 r8
je nv_wide_pick
lea rbx [nv_wide1]
nv_wide_pick:
mov r9 [rax]
lea r8 [rax+8]
cmp r9 4095
jbe nv_wide_len
mov r9 4095
nv_wide_cut:
movzx rcx [r8+r9]
and rcx 192
cmp rcx 128
jne nv_wide_len
dec r9
jne nv_wide_cut
nv_wide_len:
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
; CP_UTF8، بلا أعلام. طول صفر: الدالة بترجّع 0 والصفر بينكتب بأول المخزن
mov rcx 65001
mov rdx 0
mov [rsp+32] rbx
mov [rsp+40] 4095
calli iat_MultiByteToWideChar
shl rax 32
shr rax 32
add rax rax
movb [rbx+rax] 0
movb [rbx+rax+1] 0
mov rsp rbp
pop rbp
mov rax rbx
mov rdx 1
ret

خام_عنوان_wndproc:
lea rax [nv_wndproc]
mov rdx 1
ret

; ---- الحارس: NAHJ_TEST=1 على سطح مكتب «Default» ← وقوف برمز 3 قبل أي ShowWindow ----
; إذا ما قدرنا نعرف اسم سطح المكتب وقت الفحص: منوقف كمان (الأأمن)
خام_حارس_العرض:
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
lea rcx [nv_w_env]
lea rdx [nv_guard_buf]
mov r8 8
calli iat_GetEnvironmentVariableW
; cmp eax 1 : القيمة حرف واحد
db 83 f8 01
jne nv_guard_ok
lea rax [nv_guard_buf]
movzx rcx [rax]
cmp rcx 49
jne nv_guard_ok
movzx rcx [rax+1]
cmp rcx 0
jne nv_guard_ok
nv_guard_desktop:
calli iat_GetCurrentThreadId
mov rcx rax
calli iat_GetThreadDesktop
mov rcx rax
; UOI_NAME
mov rdx 2
lea r8 [nv_guard_buf]
mov r9 512
lea rax [rsp+40]
mov [rsp+32] rax
calli iat_GetUserObjectInformationW
db 85 c0
je nv_guard_stop
; «Default» مع صفر النهاية = 16 بايت
lea rax [nv_guard_buf]
lea rdx [nv_w_default]
mov rcx [rax]
cmp rcx [rdx]
jne nv_guard_ok
mov rcx [rax+8]
cmp rcx [rdx+8]
jne nv_guard_ok
nv_guard_stop:
mov rsp rbp
pop rbp
lea rsi [nv_s_guard]
mov rcx 3
jmp rt_die
nv_guard_ok:
mov rsp rbp
pop rbp
jmp nv_void

; ---- خطأ المكتبة: الـstdout المخزّن، وبعده «خطأ: رسالة» على stderr، وخروج 1 ----
خام_خطأ_نافذة:
cmp rdx 3
jne die_type
mov [g_path] rax
lea rsi [nv_s_prefix]
jmp rt_fail_path

; ---- إجراء النافذة ----
; rcx hwnd، rdx msg، r8 wParam، r9 lParam. ولا كود نهج ولا تخصيص بكومة نهج.
; 8 تسجيلات + 168 بايت = rsp محاذى 16 وقت النداء: [0..71] الظل ووسطاء المكدس، [80..151] PAINTSTRUCT
nv_wndproc:
push rbx
push rbp
push rdi
push rsi
push r12
push r13
push r14
push r15
sub rsp 168
mov r12 rcx
mov r13 rdx
shl r13 32
shr r13 32
mov r14 r8
mov r15 r9
lea rbx [nv_slots]
cmp r13 15
je nv_paint
cmp r13 20
je nv_erase
cmp r13 16
je nv_close
cmp r13 5
je nv_size
cmp r13 2
je nv_destroy
mov rcx r12
mov rdx r13
mov r8 r14
mov r9 r15
calli iat_DefWindowProcW
jmp nv_wnd_ret

; WM_PAINT: BeginPaint بيصادق المنطقة، فما بتتكرر الرسالة
nv_paint:
mov rcx r12
lea rdx [rsp+80]
calli iat_BeginPaint
mov rsi rax
mov rax [rbx+8]
test rax rax
je nv_paint_end
mov rcx rsi
mov rdx 0
mov r8 0
mov r9 [rbx+16]
mov rax [rbx+24]
mov [rsp+32] rax
mov rax [rbx+8]
mov [rsp+40] rax
mov [rsp+48] 0
mov [rsp+56] 0
; SRCCOPY
mov [rsp+64] 13369376
calli iat_BitBlt
nv_paint_end:
mov rcx r12
lea rdx [rsp+80]
calli iat_EndPaint
jmp nv_wnd_zero

nv_erase:
mov rax 1
jmp nv_wnd_ret

; WM_CLOSE: علم بس (خانة 4)، ورسالة فاضية حتى تصحى GetMessageW. ما منهدم النافذة هون
nv_close:
mov [rbx+32] 1
mov rcx r12
mov rdx 0
mov r8 0
mov r9 0
calli iat_PostMessageW
jmp nv_wnd_zero

; WM_SIZE: خانة 6 العرض، خانة 7 الارتفاع
nv_size:
mov rax r15
and rax 65535
mov [rbx+48] rax
mov rax r15
shr rax 16
and rax 65535
mov [rbx+56] rax
jmp nv_wnd_zero

; WM_DESTROY: خانة 5
nv_destroy:
mov [rbx+40] 1
mov rcx 0
calli iat_PostQuitMessage

nv_wnd_zero:
mov rax 0
nv_wnd_ret:
add rsp 168
pop r15
pop r14
pop r13
pop r12
pop rsi
pop rdi
pop rbp
pop rbx
ret
;;DATA
align 8
nv_s_guard:
dq 57
db d8 ae d8 b7 d8 a3 3a 20 d9 85 d9 85 d9 86 d9 88 d8 b9 20 d8 aa d8 a8 d9 8a d9 86 20 d9 86 d8 a7 d9 81 d8 b0 d8 a9 20 d9 88 d9 82 d8 aa 20 d8 a7 d9 84 d9 81 d8 ad d8 b5 0a
align 8
nv_s_prefix:
dq 8
db d8 ae d8 b7 d8 a3 3a 20
align 8
nv_w_env:
db 4e 00 4f 00 4f 00 4e 00 5f 00 54 00 45 00 53 00 54 00 00 00
align 8
nv_w_default:
db 44 00 65 00 66 00 61 00 75 00 6c 00 74 00 00 00
res nv_slots 256
res nv_wide0 8192
res nv_wide1 8192
res nv_guard_buf 512

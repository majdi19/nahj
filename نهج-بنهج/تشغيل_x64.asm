; مكتبة التشغيل x86-64 (ويندوز، kernel32 بس). بيجمّعها المجمّع المكتوب بنهج (توليد_x64.nahj).
; القيمة: rax المحتوى وrdx النوع (1 صحيح، 2 منطقي، 3 نص، 4 فراغ، 5 قائمة، 0 لسا ما تعرّف). القيمة التانية: r8 وr9.
; روتينات التشغيل بتخرّب كل السجلات ما عدا rbp وrsp. النص: [طول بالبايت][البايتات]. القائمة: [العدد][السعة][العناصر]، العنصر 16 بايت.
start:
and rsp -16
sub rsp 48
mov rcx -11
calli iat_GetStdHandle
mov [g_stdout] rax
mov rcx -12
calli iat_GetStdHandle
mov [g_stderr] rax
; طرفية أو أنبوب: تفريغ بعد كل «اطبع». ملف أو nul: تخزين كامل، ومعالج Ctrl+C حتى ما يضيع المخزن
mov rcx [g_stdout]
lea rdx [g_conmode]
calli iat_GetConsoleMode
db 85 c0
jne st_line
mov rcx [g_stdout]
calli iat_GetFileType
shl rax 32
shr rax 32
cmp rax 3
je st_line
lea rcx [rt_ctrl]
mov rdx 1
calli iat_SetConsoleCtrlHandler
jmp st_go
st_line:
mov [g_line_flush] 1
st_go:
add rsp 48
call gc_init
call main
mov rcx 0
jmp rt_exit

; ---- الخروج والأخطاء ----
rt_exit:
and rsp -16
push rcx
push rcx
call rt_flush
pop rcx
pop rcx
sub rsp 32
calli iat_ExitProcess

rt_die:
and rsp -16
push rcx
push rsi
call rt_flush
cmp [g_compiler] 0
je die_say
; وضع المترجم: سطر واضح إنه ما انكتب إشي، و«أوقف» رسالته انطبعت قبل فما منعيد خطأ المفتاح
mov rcx [g_stderr]
lea rsi [s_cm_failed]
mov r8 [rsi]
lea rdx [rsi+8]
call rt_writefile
pop rsi
push rsi
lea rax [s_key]
cmp rsi rax
je die_done
die_say:
pop rsi
push rsi
mov rcx [g_stderr]
mov r8 [rsi]
lea rdx [rsi+8]
call rt_writefile
die_done:
pop rsi
pop rcx
jmp rt_exit

; r15 دالة التقرير، rax:rdx وr8:r9 وسيطاها، rsi الرسالة القصيرة (للمترجم المستقل نفسه)
rt_report:
cmp [g_compiler] 0
je report_user
mov rcx 1
jmp rt_die
report_user:
mov [g_fn] r15
sub rsp 32
mov [rsp] rax
mov [rsp+8] rdx
mov [rsp+16] r8
mov [rsp+24] r9
calli g_fn
die_mem:
lea rsi [s_mem]
mov rcx 70
jmp rt_die
die_ovf:
lea rsi [s_ovf]
mov rcx 70
jmp rt_die
die_unsup:
lea rsi [s_unsup]
mov rcx 70
jmp rt_die
die_u_list:
lea rsi [s_u_list]
mov rcx 70
jmp rt_die
die_u_key:
cmp [g_compiler] 0
jne uk_old
mov [g_b] r8
mov [g_bt] r9
lea r15 [ن_ربط_خطأ_نوع_المفتاح]
jmp rt_report
uk_old:
lea rsi [s_u_key]
mov rcx 70
jmp rt_die
die_u_cmp:
lea rsi [s_u_cmp]
mov rcx 70
jmp rt_die
die_u_join:
lea rsi [s_u_join]
mov rcx 70
jmp rt_die
die_size:
lea rsi [s_size]
lea r15 [ن_ربط_خطأ_حجم]
jmp rt_report
die_avg:
lea rsi [s_avg]
mov rcx 1
jmp rt_die
die_sqrt:
lea rsi [s_sqrt]
lea r15 [ن_ربط_خطأ_جذر]
jmp rt_report
die_u_pow:
lea rsi [s_u_pow]
mov rcx 70
jmp rt_die
die_u_pin:
lea rsi [s_u_pin]
mov rcx 70
jmp rt_die
die_type:
lea rsi [s_type]
lea r15 [ن_ربط_خطأ_نوع]
jmp rt_report
die_div0:
lea rsi [s_div0]
lea r15 [ن_ربط_خطأ_قسمة]
jmp rt_report
die_depth:
lea rsi [s_depth]
lea r15 [ن_ربط_خطأ_عمق]
jmp rt_report
die_cond:
lea rsi [s_cond]
lea r15 [ن_ربط_خطأ_شرط]
jmp rt_report
die_index:
lea rsi [s_index]
mov rcx 1
jmp rt_die
die_undef:
lea rsi [s_undef]
lea r15 [ن_ربط_خطأ_غير_معرف]
jmp rt_report
die_key:
lea rsi [s_key]
lea r15 [ن_ربط_خطأ_مفتاح]
jmp rt_report

; ===== جسور لطبقة الأعداد المكتوبة بنهج =====
; القيمتين rax:rdx وr8:r9 -> rax:rdx. دوال نهج بتخرّب السجلات، والروتينات اللي بتلف (ترتيب، أكبر، تنسيق) بدها إياها.
nm_repeat:
push r15
lea r15 [ن_ربط_كرر]
jmp br_go
nm_cluster:
push r15
lea r15 [ن_ربط_عنقود]
jmp br_go
nm_mark_sep:
push r15
lea r15 [ن_ربط_أوله_علامة]
jmp br_go
nm_followed:
push r15
lea r15 [ن_ربط_متبوع]
jmp br_go
nm_add:
push r15
lea r15 [ن_رقم_جمع]
jmp br_go
nm_sub:
push r15
lea r15 [ن_رقم_طرح]
jmp br_go
nm_mul:
push r15
lea r15 [ن_رقم_ضرب]
jmp br_go
nm_div:
push r15
lea r15 [ن_رقم_قسمة]
jmp br_go
nm_fdiv:
push r15
lea r15 [ن_رقم_قسمة_صحيحة]
jmp br_go
nm_mod:
push r15
lea r15 [ن_رقم_باقي]
jmp br_go
nm_pow:
push r15
lea r15 [ن_رقم_أس]
jmp br_go
nm_neg:
push r15
lea r15 [ن_رقم_سالب]
jmp br_go
nm_cmp:
push r15
lea r15 [ن_رقم_قارن]
jmp br_go
nm_eq:
push r15
lea r15 [ن_رقم_يساوي]
jmp br_go
nm_sum:
push r15
lea r15 [ن_ربط_مجموع]
jmp br_go
nm_fmt_float:
push r15
lea r15 [ن_عشري_لبايتات]
jmp br_go
nm_fmt_big:
push r15
lea r15 [ن_كبير_لبايتات]
jmp br_go
nm_len_list:
push r15
lea r15 [ن_ربط_طول_قائمة]
jmp br_go
nm_eq_list:
push r15
lea r15 [ن_ربط_يساوي_قائمة]
jmp br_go
nm_eq_dict:
push r15
lea r15 [ن_ربط_يساوي_قاموس]
jmp br_go
; مسار ساخن (كل «==» على نصين): بقي بـasm. rax:rdx وr8:r9 -> منطقي، وبيحفظ rsi وrdi
nm_eq_str:
mov rcx [rax]
cmp rcx [r8]
jne es_no
push rsi
push rdi
lea rsi [rax+8]
lea rdi [r8+8]
call rt_bytes_eq
pop rdi
pop rsi
ret
es_no:
mov rax 0
mov rdx 2
ret
nm_cm_str:
push r15
lea r15 [ن_ربط_ترتيب_نص]
jmp br_go
br_go:
mov [g_fn] r15
push rbx
push rsi
push rdi
push r10
push r11
push r12
push r13
push r14
sub rsp 32
mov [rsp] rax
mov [rsp+8] rdx
mov [rsp+16] r8
mov [rsp+24] r9
calli g_fn
add rsp 32
pop r14
pop r13
pop r12
pop r11
pop r10
pop rdi
pop rsi
pop rbx
pop r15
ret

; ===== التعليمات الخام («خام_*»): الوسيط الأول rax:rdx، التاني r8:r9، التالت r10:r11 =====
; مصفوفة الأطراف (وسم 12): [طول] وبعدها 8 بايت لكل طرف. الكبير (8): [إشارة][أطراف]. العشري (7): بتاته.
خام_أطراف:
push rax
mov rcx rax
shl rcx 3
add rcx 8
call rt_alloc_raw
pop rcx
mov [rax] rcx
mov rdx 12
ret
خام_عدد_الأطراف:
mov rax [rax]
mov rdx 1
ret
خام_طرف:
mov rcx r8
shl rcx 3
add rcx rax
mov rax [rcx+8]
mov rdx 1
ret
خام_ضع_طرف:
mov rcx r8
shl rcx 3
add rcx rax
mov [rcx+8] r10
mov rdx 4
ret
خام_كبير:
push rax
push r8
mov rcx 16
call rt_alloc
pop r8
pop rcx
mov [rax] rcx
mov [rax+8] r8
mov rdx 8
ret
خام_إشارة:
mov rax [rax]
mov rdx 1
ret
خام_مقدار:
mov rax [rax+8]
mov rdx 12
ret
خام_بايتات:
push rax
mov rcx rax
add rcx 8
call rt_alloc_raw
pop rcx
mov [rax] rcx
mov rdx 3
ret
خام_طول:
mov rax [rax]
mov rdx 1
ret
خام_بايت:
mov rcx rax
add rcx r8
movzx rax [rcx+8]
mov rdx 1
ret
خام_ضع:
mov rcx rax
add rcx r8
mov rdx r10
movb [rcx+8] dl
mov rdx 4
ret
; «خام_موضع» و«خام_العملية» و«خام_أ» و«خام_ب» و«خام_المصدر» و«خام_اسم_الملف»: لتقارير الأخطاء («x64_أخطاء.nahj»)
خام_موضع:
mov rax [g_site]
mov rdx 1
ret
خام_العملية:
mov rax [g_op]
mov rdx 1
ret
خام_نص_مفهرس:
mov rax [g_text]
mov rdx 1
ret
خام_أ:
mov rax [g_a]
mov rdx [g_at]
ret
خام_ب:
mov rax [g_b]
mov rdx [g_bt]
ret
خام_المصدر:
lea rax [s_src]
mov rdx 3
ret
خام_اسم_الملف:
lea rax [s_srcname]
mov rdx 3
ret
خام_خطأ_القسمة:
jmp die_div0
خام_خطأ_الحجم:
jmp die_size
; «خام_اكتب_صيغة س» و«خام_صيغ ق»: إضافة نص أو قيمة منسّقة لـfmtbuf
خام_اكتب_صيغة:
mov rsi rax
jmp rt_fmt_lit
خام_صيغ:
jmp rt_fmt
خام_خطأ_نوع:
jmp die_type
; «خام_قارن_بايتات أ مع م مع ب»: هل بايتات «ب» كلها موجودة بـ«أ» من الإزاحة «م» (المنادي ضامن الحدود)
خام_قارن_بايتات:
lea rsi [rax+8]
add rsi r8
lea rdi [r10+8]
mov rcx [r10]
jmp rt_bytes_eq
; قراءة القوائم: «خام_كلمة ك مع م» الكلمة رقم «م»، «خام_خانة ك مع م» القيمة رقم «م»، «خام_عناصر ق» كتلة العناصر
خام_كلمة:
mov rcx r8
shl rcx 3
add rcx rax
mov rax [rcx]
mov rdx 1
ret
خام_خانة:
mov rcx r8
shl rcx 4
add rcx rax
mov rax [rcx]
mov rdx [rcx+8]
ret
خام_عناصر:
mov rax [rax+16]
mov rdx 1
ret
خام_خطأ_موقع:
jmp die_index
خام_خطأ_غير_مدعوم:
jmp die_unsup
; «خام_أول_فرق أ مع ب مع ن»: موقع أول بايت مختلف بأول «ن» بايت، أو «ن»
خام_أول_فرق:
lea rsi [rax+8]
lea rdi [r8+8]
mov rax 0
dv_loop:
cmp rax r10
jge dv_done
movzx rdx [rsi]
movzx r8 [rdi]
cmp rdx r8
jne dv_done
inc rsi
inc rdi
inc rax
jmp dv_loop
dv_done:
mov rdx 1
ret
; النص وبايتاته نفس الشكل، والثابت النصي هو نفسه
خام_بايتات_النص:
ret
خام_ثابت:
ret
خام_فشل:
jmp die_sqrt
خام_خطأ_متوسط:
jmp die_avg
خام_خطأ_أس:
jmp die_u_pow
; «س عند الفشل ص»: rax:rdx النتيجة، r8:r9 البديل
rt_orfail:
cmp rdx 9
jne die_type
mov rcx [rax+16]
cmp [rcx] 0
je of_other
cmp [rcx] 3
je of_other
mov rax [rcx+16]
mov rdx [rcx+24]
ret
of_other:
mov rax r8
mov rdx r9
ret

; «نتيجة»: نوعها 9، ومحتواها قائمة [ناجح، الحمولة] (الحمولة: العدد أو رسالة الفشل)
خام_نتيجة:
mov rdx 9
ret
; 0 صحيح صغير، 1 صحيح 64، 2 كبير، 3 عشري، 4 نص، 5 قائمة، 6 غيره
خام_نوع:
cmp rdx 1
je ty_int
mov rcx 2
cmp rdx 8
je ty_done
mov rcx 3
cmp rdx 7
je ty_done
mov rcx 4
cmp rdx 3
je ty_done
mov rcx 5
cmp rdx 5
je ty_done
mov rcx 6
jmp ty_done
ty_int:
mov rcx 1
cmp rax -1073741824
jl ty_done
cmp rax 1073741823
jg ty_done
mov rcx 0
ty_done:
mov rax rcx
mov rdx 1
ret
خام_وسم:
mov rax rdx
mov rdx 1
ret
خام_عدم:
mov rcx 0
cmp rdx 0
jne nu_done
mov rcx 1
nu_done:
mov rax rcx
mov rdx 2
ret
خام_قيمة_منطقي:
mov rdx 1
ret
خام_عالي:
shr rax 32
mov rdx 1
ret
خام_واطي:
mov rcx 4294967295
and rax rcx
mov rdx 1
ret
خام_من_نصفين:
shl rax 32
add rax r8
mov rdx 7
ret
خام_جمع_ع:
db 66 48 0f 6e c0
db 66 49 0f 6e c8
db f2 0f 58 c1
jmp fp_done
خام_طرح_ع:
db 66 48 0f 6e c0
db 66 49 0f 6e c8
db f2 0f 5c c1
jmp fp_done
خام_ضرب_ع:
db 66 48 0f 6e c0
db 66 49 0f 6e c8
db f2 0f 59 c1
jmp fp_done
خام_قسمة_ع:
db 66 48 0f 6e c0
db 66 49 0f 6e c8
db f2 0f 5e c1
jmp fp_done
خام_جذر:
db 66 48 0f 6e c0
db f2 0f 51 c0
jmp fp_done
خام_لعشري:
db f2 48 0f 2a c0
fp_done:
db 66 48 0f 7e c0
mov rdx 7
ret
; أ < ب: «ucomisd ب أ» ثم «أكبر» (غير المرتّب خطأ)
خام_أقل_ع:
db 66 48 0f 6e c0
db 66 49 0f 6e c8
db 66 0f 2e c8
db 0f 97 c0
db 0f b6 c0
mov rdx 2
ret
خام_يساوي_ع:
db 66 48 0f 6e c0
db 66 49 0f 6e c8
db 66 0f 2e c1
db 0f 94 c0
db 0f 9b c1
db 0f b6 c0
db 0f b6 c9
and rax rcx
mov rdx 2
ret
; من 2^52 وفوق (و∞ ومش_عدد) القيمة هي هي
خام_أرضية:
mov rcx rax
shl rcx 1
shr rcx 53
cmp rcx 1075
jae fl_done
db 66 48 0f 6e c0
db f2 48 0f 2c c0
db f2 48 0f 2a c8
db 66 0f 2e c8
jbe fl_back
dec rax
fl_back:
db f2 48 0f 2a c0
db 66 48 0f 7e c0
fl_done:
mov rdx 7
ret

; ---- الكتابة ----
; rcx المقبض، rdx البداية، r8 الطول
rt_writefile:
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
mov rsi rdx
mov rdi r8
mov r12 rcx
; الكونسول بدها UTF-16 (متل المحرك)؛ غيرها بايتات كما هي
lea rdx [g_conmode]
calli iat_GetConsoleMode
db 85 c0
jne wc_loop
wf_loop:
cmp rdi 0
jle wf_done
mov rcx r12
mov rdx rsi
mov r8 rdi
lea r9 [g_written]
mov [g_written] 0
mov [rsp+32] 0
calli iat_WriteFile
db 85 c0
je wf_done
mov rax [g_written]
cmp rax 0
je wf_done
add rsi rax
sub rdi rax
jmp wf_loop
wf_done:
mov rsp rbp
pop rbp
ret
; قطع لحد 8000 بايت، وما بتنقص حرف بالنص
wc_loop:
cmp rdi 0
jle wf_done
mov r13 rdi
cmp r13 8000
jle wc_cut
mov r13 8000
wc_back:
movzx rax [rsi+r13]
cmp rax 128
jl wc_cut
cmp rax 191
jg wc_cut
dec r13
cmp r13 7996
jg wc_back
wc_cut:
mov rcx 65001
mov rdx 0
mov r8 rsi
mov r9 r13
lea rax [wcon]
mov [rsp+32] rax
mov [rsp+40] 8192
calli iat_MultiByteToWideChar
shl rax 32
shr rax 32
mov r8 rax
mov rcx r12
lea rdx [wcon]
lea r9 [g_written]
mov [rsp+32] 0
calli iat_WriteConsoleW
add rsi r13
sub rdi r13
jmp wc_loop

; ---- الإدخال («اسأل») ----
; rax:rdx السؤال -> نص السطر بلا نهايته
rt_ask:
call rt_say
call rt_flush
call rt_read_line
jmp rt_from_fmt

; «اسأل_عدد»: بيعيد السؤال لحد ما ييجي رقم
rt_ask_number:
sub rsp 16
mov [rsp] rax
mov [rsp+8] rdx
an_loop:
mov rax [rsp]
mov rdx [rsp+8]
call rt_ask
sub rsp 16
mov [rsp] rax
mov [rsp+8] rdx
call ن_ربط_رقم_الجواب
add rsp 16
cmp rdx 2
jne an_done
lea rsi [s_ask_again]
mov rcx [rsi]
add rsi 8
call rt_write
jmp an_loop
an_done:
add rsp 16
ret

die_eof:
lea rsi [s_eof]
lea r15 [ن_ربط_خطأ_إدخال]
jmp rt_report
خام_خطأ_خانات:
die_u_digits:
lea rsi [s_u_digits]
mov rcx 70
jmp rt_die

; سطر من stdin -> fmtbuf (وطوله g_fmt_pos). ولا بايت = X016، وUTF-8 غلط = X016 (متل المحرك)
rt_read_line:
push rbp
mov rbp rsp
and rsp -16
sub rsp 64
mov rcx -10
calli iat_GetStdHandle
mov r12 rax
mov [g_fmt_pos] 0
mov rcx r12
lea rdx [g_conmode]
calli iat_GetConsoleMode
db 85 c0
jne rl_console
; أنبوب أو ملف: الباقي بعد السطر بيضل بـinbuf
rl_next:
mov rax [g_in_pos]
mov rcx [g_in_len]
cmp rax rcx
jl rl_have
mov rcx r12
lea rdx [inbuf]
mov r8 65536
lea r9 [g_written]
mov [g_written] 0
mov [rsp+32] 0
calli iat_ReadFile
db 85 c0
je rl_end
mov rax [g_written]
cmp rax 0
je rl_end
mov [g_in_len] rax
mov [g_in_pos] 0
rl_have:
lea rsi [inbuf]
add rsi [g_in_pos]
movzx rbx [rsi]
inc [g_in_pos]
mov rax [g_fmt_pos]
cmp rax 33000000
jg die_mem
lea rdi [fmtbuf]
add rdi rax
movb [rdi] bl
inc [g_fmt_pos]
cmp rbx 10
jne rl_next
jmp rl_end
; الكونسول: UTF-16، وCtrl+Z بتنهي القراءة (متل المحرك). r13 عدد الوحدات
rl_console:
mov r13 0
rc_next:
cmp r13 60000
jg die_mem
lea rax [g_rcc]
mov [rax] 16
mov [rax+8] 67108864
mov [rsp+32] rax
mov rcx r12
lea rdx [winbuf]
add rdx r13
add rdx r13
mov r8 4096
lea r9 [g_written]
mov [g_written] 0
calli iat_ReadConsoleW
db 85 c0
je rc_done
mov rax [g_written]
cmp rax 0
je rc_done
add r13 rax
lea rsi [winbuf]
add rsi r13
add rsi r13
sub rsi 2
movzx rcx [rsi]
movzx rdx [rsi+1]
shl rdx 8
add rcx rdx
cmp rcx 10
je rc_done
cmp rcx 26
jne rc_next
dec r13
cmp rax 1
je rc_done
jmp rc_next
rc_done:
cmp r13 0
je rl_end
mov rcx 65001
mov rdx 0
lea r8 [winbuf]
mov r9 r13
lea rax [fmtbuf]
mov [rsp+32] rax
mov [rsp+40] 200000
mov [rsp+48] 0
mov [rsp+56] 0
calli iat_WideCharToMultiByte
shl rax 32
shr rax 32
mov [g_fmt_pos] rax
rl_end:
cmp [g_fmt_pos] 0
je die_eof
mov rcx 65001
mov rdx 8
lea r8 [fmtbuf]
mov r9 [g_fmt_pos]
mov [rsp+32] 0
mov [rsp+40] 0
calli iat_MultiByteToWideChar
db 85 c0
je die_eof
call rt_stdin_bom
lea rdi [fmtbuf]
cmp rsi rdi
je rl_trim
mov rcx [g_fmt_pos]
sub rcx 3
je die_eof
mov [g_fmt_pos] rcx
db f3 a4
rl_trim:
mov rax [g_fmt_pos]
cmp rax 0
je rl_ret
lea rsi [fmtbuf]
add rsi rax
dec rsi
movzx rcx [rsi]
cmp rcx 10
je rl_cut
cmp rcx 13
jne rl_ret
rl_cut:
dec [g_fmt_pos]
jmp rl_trim
rl_ret:
mov rsp rbp
pop rbp
ret

; آخر كل «اطبع»
rt_line_end:
cmp [g_line_flush] 0
jne rt_flush
cmp [g_stop] 0
jne rt_ctrl_exit
ret
rt_ctrl_exit:
and rsp -16
sub rsp 32
call rt_flush
mov rcx 3221225786
calli iat_ExitProcess

; Ctrl+C / Ctrl+Break (خيط من ويندوز): المخزن بيفرّغه الخيط الأساسي عند «اطبع» الجاي،
; وإذا ما طبع خلال 300 مللي منفرّغه هون. الرجوع بصفر = الإنهاء الافتراضي
rt_ctrl:
push rbp
mov rbp rsp
push rbx
push rsi
push rdi
push r12
push r13
push r14
push r15
sub rsp 40
mov [g_stop] 1
mov rcx 300
calli iat_Sleep
call rt_flush
add rsp 40
pop r15
pop r14
pop r13
pop r12
pop rdi
pop rsi
pop rbx
pop rbp
mov rax 0
ret

rt_flush:
mov rcx [g_stdout]
lea rdx [outbuf]
mov r8 [g_out_len]
mov [g_out_len] 0
jmp rt_writefile

; rsi البداية، rcx الطول
rt_write:
mov rax [g_out_len]
add rax rcx
cmp rax 65536
jle wr_fits
push rsi
push rcx
call rt_flush
pop rcx
pop rsi
cmp rcx 65536
jle wr_fits
mov r8 rcx
mov rdx rsi
mov rcx [g_stdout]
jmp rt_writefile
wr_fits:
lea rdi [outbuf]
add rdi [g_out_len]
add [g_out_len] rcx
db f3 a4
ret

rt_newline:
lea rsi [c_nl]
mov rcx 1
jmp rt_write
rt_space:
lea rsi [c_sp]
mov rcx 1
jmp rt_write

; جامع الذاكرة لـx64: تعليم وكنس محافظ بلا تحريك. الشرح بـ«خطة-جامع-x64.md».
; القطعة: [الحجم بالبايت (مضاعف 16) + أعلام بأول 4 بتات][وصلة] وبعدها بايتات المستعمل. الأعلام: 1 معلَّم، 2 بلا مسح، 4 فراغ.
; خريطة البدايات: بت لكل 16 بايت من الكومة، 1 = هون رأس كائن حيّ.
; تعليمات البتات مكتوبة db لأنه المجمّع ما بيعرفها: bt/bts/btr [سجل] سجل.

; ---- الإقلاع: من start قبل main ----
gc_init:
push rbp
mov rbp rsp
lea rax [rbp+64]
mov [g_stack_base] rax
and rsp -16
sub rsp 32
; حجز 3 جيجا عناوين (بلا تثبيت)
mov rcx 0
mov rdx 3221225472
mov r8 8192
mov r9 4
calli iat_VirtualAlloc
test rax rax
je die_mem
mov [g_hp_base] rax
mov [g_hp_commit] rax
mov rdx 3221225472
add rdx rax
mov [g_hp_limit] rdx
; خريطة البدايات: 3 جيجا / 128
mov rcx 0
mov rdx 25165824
mov r8 12288
mov r9 4
calli iat_VirtualAlloc
test rax rax
je die_mem
mov [g_bm] rax
mov rax [gc_stress_every]
mov [g_stress_left] rax
mov rsp rbp
pop rbp
ret

; ---- التخصيص ----  rcx عدد البايتات -> rax (أصفار دايمًا). بيخرّب rcx وrdx بس.
; rt_alloc: كائن بينمسح (فيه مؤشرات). rt_alloc_raw: بلا مسح (نص، بايتات، أطراف).
rt_alloc:
mov rdx 0
jmp al_go
rt_alloc_raw:
mov rdx 2
al_go:
; الرأس 16، وبايت زيادة على الأقل: المؤشر لـ«بعد آخر بايت» بيضل جوّا كائنه
add rcx 32
js die_mem
and rcx -16
; وضع التعذيب: كل ن تخصيص جمع إجباري، والباقي بيمشي بالمسار العادي
cmp [g_stress_left] 0
je al_retry
dec [g_stress_left]
jne al_retry
mov rax [gc_stress_every]
mov [g_stress_left] rax
mov [g_stress_now] 1
jmp al_slow_s
al_retry:
mov rax [g_cur]
add rcx rax
cmp rcx [g_cur_end]
ja al_slow
mov [g_cur] rcx
sub rcx rax
or rdx rcx
mov [rax] rdx
mov [rax+8] 0
cmp rax [g_hiwater]
jae al_fresh
; ذاكرة انستعملت قبل: تصفير
; الكائن الصغير (أغلب الطلبات) بحلقة 16 بايت: «rep stos» إلها كلفة بداية
cmp rcx 144
ja al_zbig
push rax
add rcx rax
add rax 16
al_zloop:
cmp rax rcx
jae al_zdone
mov [rax] 0
mov [rax+8] 0
add rax 16
jmp al_zloop
al_zbig:
push rdi
push rax
lea rdi [rax+16]
sub rcx 16
mov rax 0
db f3 aa
pop rax
pop rdi
jmp al_zend
al_zdone:
pop rax
al_zend:
mov rcx [g_cur]
cmp rcx [g_hiwater]
jbe al_bit
al_fresh:
mov rcx [g_cur]
mov [g_hiwater] rcx
al_bit:
mov rdx rax
sub rdx [g_hp_base]
shr rdx 4
; «bts» على سجل: شكلها على الذاكرة بطيء
mov rcx rdx
shr rcx 6
shl rcx 3
add rcx [g_bm]
push r8
mov r8 [rcx]
db 49 0f ab d0
mov [rcx] r8
pop r8
add rax 16
ret

; المسار البطيء: المنطقة الحالية ما بتكفّي. r12 الحجم، r13 العلم، r14 جمعنا بهالنداء؟
al_slow:
sub rcx rax
al_slow_s:
push rbp
mov rbp rsp
push rbx
push rsi
push rdi
push r8
push r9
push r10
push r11
push r12
push r13
push r14
push r15
and rsp -16
sub rsp 32
mov r12 rcx
mov r13 rdx
mov r14 0
call gc_close
cmp [g_stress_now] 0
je sl_find
mov [g_stress_now] 0
call gc_collect
mov r14 1
sl_find:
; قائمتين: الفراغات الصغيرة (g_free) والكبيرة من 64 ك.ب وطالع (g_free_big)، والتنتين بترتيب العناوين.
; طلب صغير: بنسحب من الصغيرة لحد ما واحد يكفّي (الأصغر منه بينترك للجمع الجاي)، فكل فراغ بينشاف مرة وحدة بالدورة.
; طلب كبير، أو الصغيرة خلصت: أول فراغ بيكفّي من الكبيرة، بلا ما نرمي إشي (القائمة قصيرة: فراغاتها كبيرة)
cmp r12 65536
jae sl_big
sl_loop:
mov rbx [g_free]
test rbx rbx
je sl_big
mov rdx [rbx+8]
mov [g_free] rdx
mov rax [rbx]
and rax -16
cmp rax r12
jb sl_loop
jmp sl_use
sl_big:
lea rsi [g_free_big]
sl_big_loop:
mov rbx [rsi]
test rbx rbx
je sl_none
mov rax [rbx]
and rax -16
cmp rax r12
jae sl_take
lea rsi [rbx+8]
jmp sl_big_loop
sl_take:
mov rdx [rbx+8]
mov [rsi] rdx
sl_use:
mov [g_cur] rbx
mov [g_cur_start] rbx
add rax rbx
mov [g_cur_end] rax
jmp sl_done
sl_none:
test r14 r14
jne sl_grow
; بنجمع بس إذا انخصّص من آخر جمع 88 ميجا على الأقل وقد الحيّ وقتها؛ وإلا بنكبّر
mov rax [g_since]
cmp rax 92274688
jb sl_grow
cmp rax [g_live]
jb sl_grow
call gc_collect
mov r14 1
jmp sl_find
sl_grow:
mov rdx r12
add rdx 65535
and rdx -65536
cmp rdx 16777216
jae sg_room
mov rdx 16777216
sg_room:
mov rcx [g_hp_commit]
mov rax [g_hp_limit]
sub rax rcx
cmp rdx rax
jbe sg_fits
mov rdx rax
sg_fits:
cmp rdx r12
jb sg_full
mov r15 rdx
mov rbx rcx
mov r8 4096
mov r9 4
calli iat_VirtualAlloc
test rax rax
je sg_full
mov [g_cur] rbx
mov [g_cur_start] rbx
add rbx r15
mov [g_cur_end] rbx
mov [g_hp_commit] rbx
jmp sl_done
sg_full:
test r14 r14
jne die_mem
call gc_collect
mov r14 1
jmp sl_find
sl_done:
mov rcx r12
mov rdx r13
lea rsp [rbp-88]
pop r15
pop r14
pop r13
pop r12
pop r11
pop r10
pop r9
pop r8
pop rdi
pop rsi
pop rbx
pop rbp
jmp al_retry

; سكّر المنطقة الحالية: الباقي منها بيصير قطعة فراغ برأس (الكنس بيمشي على الرؤوس)، وبترجع مع الجمع الجاي
gc_close:
mov rax [g_cur]
test rax rax
je gcl_ret
mov rdx rax
sub rdx [g_cur_start]
add [g_since] rdx
mov rdx [g_cur_end]
sub rdx rax
je gcl_zero
or rdx 4
mov [rax] rdx
mov [rax+8] 0
add rax 16
cmp rax [g_hiwater]
jbe gcl_zero
mov [g_hiwater] rax
gcl_zero:
mov [g_cur] 0
mov [g_cur_end] 0
mov [g_cur_start] 0
gcl_ret:
ret

; ---- الجمع ----  بيخرّب كل السجلات ما عدا r12 وr13 وr14 (المنادي حافظها على الكومة، وهناك بتنمسح كجذور)
; r12 أول الكومة، r13 آخر المثبّت، r14 خريطة البدايات
gc_collect:
push r12
push r13
push r14
inc [g_gc_count]
mov [g_gray] 0
mov r12 [g_hp_base]
mov r13 [g_hp_commit]
mov r14 [g_bm]
mov rsi rsp
mov rdi [g_stack_base]
call gc_scan
lea rsi [g_roots_begin]
lea rdi [g_roots_end]
call gc_scan
lea rsi [g_data]
lea rdi [rsi+8]
call gc_scan
lea rsi [g_path]
lea rdi [rsi+8]
call gc_scan
lea rsi [g_file]
lea rdi [rsi+8]
call gc_scan
gd_loop:
mov rbx [g_gray]
test rbx rbx
je gd_done
mov rax [rbx+8]
mov [g_gray] rax
mov rdi [rbx]
and rdi -16
add rdi rbx
lea rsi [rbx+16]
call gc_scan
jmp gd_loop
gd_done:
call gc_sweep
pop r14
pop r13
pop r12
ret

; كل كلمة من rsi لحد rdi: إذا جوّا الكومة بتتعلّم
gc_scan:
cmp rsi rdi
jae gs_ret
mov rax [rsi]
add rsi 8
cmp rax r12
jb gc_scan
cmp rax r13
jae gc_scan
call gc_mark
jmp gc_scan
gs_ret:
ret

; rax عنوان جوّا الكومة (ممكن بنص كائن): علّم كائنه إذا حيّ. بيخرّب rcx وrdx وr8 بس
gc_mark:
mov rdx rax
sub rdx r12
shr rdx 4
gm_back:
mov rcx rdx
shr rcx 6
shl rcx 3
mov r8 [r14+rcx]
db 49 0f a3 d0
jb gm_found
; كلمة كاملة من الخريطة أصفار: اقفز 64 خانة
mov rcx rdx
and rcx 63
cmp rcx 63
jne gm_step
mov rcx rdx
shr rcx 6
shl rcx 3
cmp [r14+rcx] 0
jne gm_step
sub rdx 64
js gm_ret
jmp gm_back
gm_step:
sub rdx 1
js gm_ret
jmp gm_back
gm_found:
shl rdx 4
add rdx r12
mov rcx [rdx]
mov r8 rcx
and r8 1
jne gm_ret
mov r8 rcx
and r8 -16
add r8 rdx
cmp rax r8
jae gm_ret
or rcx 1
mov [rdx] rcx
mov r8 rcx
and r8 2
jne gm_ret
mov r8 [g_gray]
mov [rdx+8] r8
mov [g_gray] rdx
gm_ret:
ret

; الكنس: مشي خطي. غير المعلَّم بيصير فراغ، والفراغات المتجاورة بتندمج
gc_sweep:
mov [g_free] 0
mov [g_free_big] 0
mov rsi r12
lea rdi [g_free]
lea r9 [g_free_big]
mov rbx 0
mov r15 0
sw_loop:
cmp rsi r13
jae sw_done
mov rcx [rsi]
mov rdx rcx
and rdx -16
mov r8 rcx
and r8 1
je sw_dead
and rcx -2
mov [rsi] rcx
add r15 rdx
call sw_link
mov rbx 0
add rsi rdx
jmp sw_loop
sw_dead:
mov r8 rcx
and r8 4
jne sw_free
mov r8 rsi
sub r8 r12
shr r8 4
mov rax r8
shr rax 6
shl rax 3
add rax r14
mov r10 [rax]
db 4d 0f b3 c2
mov [rax] r10
; وضع التعذيب: سمّ بالكائن الميّت، فأي قراءة منه بعد هيك بتبيّن
cmp [gc_stress_every] 0
je sw_free
push rdi
push rdx
lea rdi [rsi+16]
mov rcx rdx
sub rcx 16
mov rax 204
db f3 aa
pop rdx
pop rdi
sw_free:
test rbx rbx
je sw_new
add [rbx] rdx
add rsi rdx
jmp sw_loop
sw_new:
mov rcx rdx
or rcx 4
mov [rsi] rcx
mov [rsi+8] 0
mov rbx rsi
add rsi rdx
jmp sw_loop
sw_done:
call sw_link
mov [g_live] r15
mov [g_since] 0
ret

; الفراغ اللي خلص (rbx، إذا في) بينضاف لآخر قائمته: الكبيرة (r9 ذيلها) أو الصغيرة (rdi ذيلها)
sw_link:
test rbx rbx
je swl_ret
mov rcx [rbx]
and rcx -16
cmp rcx 65536
jae swl_big
mov [rdi] rbx
lea rdi [rbx+8]
ret
swl_big:
mov [r9] rbx
lea r9 [rbx+8]
swl_ret:
ret

; ---- القوائم ----  rcx السعة -> rax
rt_list_new:
cmp rcx 4
jge ln_ok
mov rcx 4
ln_ok:
push rcx
mov rcx 40
call rt_alloc
pop rcx
push rax
push rcx
shl rcx 4
call rt_alloc
pop rcx
pop rdx
mov [rdx] 0
mov [rdx+8] rcx
mov [rdx+16] rax
mov rax rdx
ret

; rbx القائمة، r8:r9 القيمة. المسار السريع هون، والتكبير بنهج
rt_push:
mov rax [rbx]
cmp rax [rbx+8]
jl pu_room
push r9
push r8
mov rax rbx
mov rdx 5
call nm_grow
pop r8
pop r9
mov rax [rbx]
pu_room:
mov rcx rax
shl rcx 4
add rcx [rbx+16]
mov [rcx] r8
mov [rcx+8] r9
inc [rbx]
ret
nm_grow:
push r15
lea r15 [ن_ربط_كبر_قائمة]
jmp br_go

; نسخة سطحية من القائمة أو القاموس، وأي نوع تاني بيضل هو
rt_clone:
cmp rdx 5
je cl_go
cmp rdx 6
je cl_go
ret
cl_go:
push r15
lea r15 [ن_ربط_انسخ_قائمة]
jmp br_go

; ===== أوّليات القوائم =====
; «خام_كتلة ن»: ذاكرة مصفّرة بيمسحها الجامع، بترجع عنوانها
خام_كتلة:
mov rcx rax
call rt_alloc
mov rdx 1
ret
; «خام_قائمة سعة» -> قائمة فاضية
خام_قائمة:
mov rcx rax
call rt_list_new
mov rdx 1
ret
خام_موسوم:
mov rdx r8
ret
خام_ضع_كلمة:
shl r8 3
add rax r8
mov [rax] r10
ret
خام_ضع_خانة:
shl r8 4
add rax r8
mov [rax] r10
mov [rax+8] r11
ret
; «خام_انسخ هدف مع مصدر مع ن»: «ن» بايت من الأول للآخر
خام_انسخ:
mov rdi rax
mov rsi r8
mov rcx r10
db f3 a4
mov rdx 1
ret
; «خام_حدود موقع مع طول» -> الموقع من صفر، أو خطأ الموقع
خام_حدود:
mov r10 rax
mov rcx r8
call rt_bounds
mov rax r10
mov rdx 1
ret

; ---- التنسيق ----
rt_fmt_lit:
mov rcx [rsi]
add rsi 8
rt_fmt_bytes:
mov rax [g_fmt_pos]
add rax rcx
cmp rax 33554432
jg die_mem
lea rdi [fmtbuf]
add rdi [g_fmt_pos]
mov [g_fmt_pos] rax
db f3 a4
ret

rt_fmt:
cmp rdx 1
je rt_fmt_int
cmp rdx 3
je fm_str
cmp rdx 2
je fm_bool
cmp rdx 5
je fm_list
cmp rdx 6
je fm_dict
cmp rdx 7
je fm_float
cmp rdx 8
je fm_big
cmp rdx 9
je fm_result
lea rsi [s_none]
jmp rt_fmt_lit
fm_result:
mov rcx [rax+16]
cmp [rcx] 3
jne fm_has
lea rsi [s_nothing]
jmp rt_fmt_lit
fm_has:
push rcx
lea rsi [s_some]
cmp [rcx] 2
je fm_tag
lea rsi [s_ok]
cmp [rcx] 0
jne fm_tag
lea rsi [s_fail]
fm_tag:
call rt_fmt_lit
pop rcx
mov rax [rcx+16]
mov rdx [rcx+24]
jmp rt_fmt
fm_float:
call nm_fmt_float
mov rsi rax
jmp rt_fmt_lit
fm_big:
call nm_fmt_big
mov rsi rax
jmp rt_fmt_lit
fm_bool:
lea rsi [s_false]
test rax rax
je rt_fmt_lit
lea rsi [s_true]
jmp rt_fmt_lit
fm_str:
push rax
lea rsi [s_quote]
call rt_fmt_lit
pop rsi
call rt_fmt_lit
lea rsi [s_quote]
jmp rt_fmt_lit
fm_list:
push r15
lea r15 [ن_ربط_صيغ_قائمة]
jmp br_go
fm_dict:
push r15
lea r15 [ن_ربط_صيغ_قاموس]
jmp br_go

rt_fmt_int:
lea rdi [numbuf]
add rdi 32
mov rbx 0
cmp rax 0
jge fi_pos
mov rbx 1
neg rax
fi_pos:
mov rcx 10
fi_loop:
xor rdx rdx
div rcx
add rdx 48
dec rdi
movb [rdi] dl
test rax rax
jnz fi_loop
test rbx rbx
jz fi_emit
dec rdi
movb [rdi] 45
fi_emit:
mov rsi rdi
lea rcx [numbuf]
add rcx 32
sub rcx rdi
jmp rt_fmt_bytes

rt_tostr:
cmp rdx 3
je ts_ret
mov [g_fmt_pos] 0
call rt_fmt
rt_from_fmt:
mov rcx [g_fmt_pos]
add rcx 8
call rt_alloc_raw
mov rcx [g_fmt_pos]
mov [rax] rcx
lea rsi [fmtbuf]
lea rdi [rax+8]
db f3 a4
mov rdx 3
ts_ret:
ret

rt_say:
cmp rdx 3
jne sy_fmt
mov rcx [rax]
lea rsi [rax+8]
jmp rt_write
sy_fmt:
mov [g_fmt_pos] 0
call rt_fmt
lea rsi [fmtbuf]
mov rcx [g_fmt_pos]
jmp rt_write

; rax نص، r8 نص -> rax
rt_concat:
push rax
push r8
mov rcx [rax]
add rcx [r8]
push rcx
add rcx 8
call rt_alloc_raw
pop rcx
mov [rax] rcx
lea rdi [rax+8]
pop r8
pop rsi
mov rcx [rsi]
add rsi 8
db f3 a4
mov rcx [r8]
lea rsi [r8+8]
db f3 a4
mov rdx 3
ret

; ---- العمليات (المسار البطيء) ----
rt_add:
cmp rdx r9
jne nm_add
cmp rdx 3
je rt_concat
cmp rdx 5
je ad_list
jmp nm_add
ad_list:
push r15
lea r15 [ن_ربط_اجمع_قوائم]
jmp br_go

; المحرك بيقبل نص×صحيح وقائمة×صحيح؛ هون مش مدعومين. غيرهم خطأ نوع
rt_mul_slow:
cmp rdx 3
je nm_repeat
cmp rdx 5
je nm_repeat
cmp r9 3
je nm_repeat
cmp r9 5
je nm_repeat
jmp nm_mul

; المسار السريع صحيح 64 بت، وكل إشي تاني (طفحان، كبير، عشري) بطبقة الأعداد المكتوبة بنهج
rt_sub:
jmp nm_sub
rt_div:
jmp nm_div

rt_neg:
cmp rdx 1
jne nm_neg
neg rax
jo ng_ovf
ret
ng_ovf:
neg rax
jmp nm_neg

rt_floordiv:
cmp rdx 1
jne nm_fdiv
cmp r9 1
jne nm_fdiv
cmp r8 0
je die_div0
cmp r8 -1
jne fd_go
neg rax
jo fd_ovf
ret
fd_ovf:
neg rax
jmp nm_fdiv
fd_go:
cqo
idiv r8
test rdx rdx
je fd_done
xor rdx r8
jns fd_done
dec rax
fd_done:
mov rdx 1
ret

rt_mod:
cmp rdx 1
jne nm_mod
cmp r9 1
jne nm_mod
cmp r8 0
je die_div0
cmp r8 -1
jne md_go
mov rax 0
ret
md_go:
cqo
idiv r8
mov rax rdx
test rax rax
je md_done
mov rcx rax
xor rcx r8
jns md_done
add rax r8
md_done:
mov rdx 1
ret

rt_pow:
cmp rdx 1
jne nm_pow
cmp r9 1
jne nm_pow
cmp r8 0
jl nm_pow
mov r10 rax
mov r11 r8
mov rcx rax
mov rax 1
pw_loop:
test r8 r8
je pw_done
mov rdx r8
and rdx 1
je pw_skip
imul rax rcx
jo pw_ovf
pw_skip:
shr r8 1
test r8 r8
je pw_done
imul rcx rcx
jo pw_ovf
jmp pw_loop
pw_done:
mov rdx 1
ret
pw_ovf:
mov rax r10
mov r8 r11
mov rdx 1
mov r9 1
jmp nm_pow

; المساواة العميقة -> rax 0/1، rdx 2
rt_eq:
cmp rdx 7
je eq_num
cmp rdx 8
je eq_num
cmp r9 7
je eq_num_right
cmp r9 8
je eq_num_right
cmp rdx r9
jne eq_no
cmp rdx 9
je nm_eq_list
cmp rdx 3
je nm_eq_str
cmp rdx 5
je eq_ref
cmp rdx 6
je eq_ref
cmp rdx 4
je eq_yes
cmp rax r8
je eq_yes
eq_no:
mov rax 0
mov rdx 2
ret
eq_num:
cmp r9 1
je nm_eq
cmp r9 7
je nm_eq
cmp r9 8
je nm_eq
jmp eq_no
eq_num_right:
cmp rdx 1
je nm_eq
jmp eq_no
eq_yes:
mov rax 1
mov rdx 2
ret
; قائمة أو قاموس: نفس الكائن متساوي بلا فحص (متل المحرك، بيبيّن مع «مش_عدد»)
eq_ref:
cmp rax r8
je eq_yes
cmp rdx 5
je nm_eq_list
jmp nm_eq_dict

; الترتيب -> rax = -1 أو 0 أو 1
rt_cmp:
cmp rdx 7
je cm_num
cmp rdx 8
je cm_num
cmp r9 7
je cm_num
cmp r9 8
je cm_num
cmp rdx r9
jne die_type
cmp rdx 1
je cm_int
cmp rdx 3
je nm_cm_str
cmp rdx 5
je cm_list
jmp die_type
; مش_عدد ما بينرتّب (ناتج 2): «g_nan» جواب بيخلّي المقارنة المطلوبة خطأ
cm_num:
call nm_cmp
cmp rax 2
jne cm_ready
mov rax [g_nan]
cm_ready:
ret
; قائمتين: عنصر عنصر وبعدين الطول («compare_values»). «g_nan»=2 هون: مش_عدد جوّا قائمة خطأ متل المحرك
cm_list:
mov rcx [g_nan]
push rcx
mov rcx 2
mov [g_nan] rcx
push rax
push r8
mov rcx 0
push rcx
cmls_next:
mov rcx [rsp]
mov rax [rsp+16]
mov r8 [rsp+8]
cmp rcx [rax]
jge cmls_end
cmp rcx [r8]
jge cmls_end
mov rax [rax+16]
mov r8 [r8+16]
shl rcx 4
add rax rcx
add r8 rcx
mov rdx [rax+8]
mov rax [rax]
mov r9 [r8+8]
mov r8 [r8]
call rt_cmp
cmp rax 2
je die_type
cmp rax 0
jne cmls_out
mov rcx [rsp]
inc rcx
mov [rsp] rcx
jmp cmls_next
cmls_end:
mov rax [rsp+16]
mov rax [rax]
mov r8 [rsp+8]
mov r8 [r8]
cmp rax r8
jl cmls_lt
jg cmls_gt
mov rax 0
jmp cmls_out
cmls_lt:
mov rax -1
jmp cmls_out
cmls_gt:
mov rax 1
cmls_out:
add rsp 24
pop rcx
mov [g_nan] rcx
ret
cm_int:
cmp rax r8
jl cm_lt
jg cm_gt
cm_eq:
mov rax 0
ret
cm_lt:
mov rax -1
ret
cm_gt:
mov rax 1
ret

; ---- حروف النص ----
; العنقود = حرف أساس وبعده علامات التركيب (UAX29 على الكتابات اللي بجدول «class_table»).
; أي حرف برّا الجدول (إيموجي، هندية، تايلاندية، \r ...): خروج برمز 70 ورسالة، مش تقسيم تخميني
; rsi الموقع -> rax رقم الحرف، rdx عرضه بالبايت (بيخرّب rcx)
rt_decode:
movzx rax [rsi]
mov rdx 1
cmp rax 128
jb dc_done
cmp rax 224
jae dc_three
sub rax 192
shl rax 6
movzx rcx [rsi+1]
sub rcx 128
add rax rcx
mov rdx 2
ret
dc_three:
cmp rax 240
jae dc_four
sub rax 224
shl rax 6
movzx rcx [rsi+1]
sub rcx 128
add rax rcx
shl rax 6
movzx rcx [rsi+2]
sub rcx 128
add rax rcx
mov rdx 3
ret
dc_four:
sub rax 240
shl rax 6
movzx rcx [rsi+1]
sub rcx 128
add rax rcx
shl rax 6
movzx rcx [rsi+2]
sub rcx 128
add rax rcx
shl rax 6
movzx rcx [rsi+3]
sub rcx 128
add rax rcx
mov rdx 4
dc_done:
ret

; rsi موقع العنقود، r13 آخر النص -> rcx عرضه بالبايت (بيحافظ على rsi وr13)
rt_cluster:
movzx rax [rsi]
cmp rax 13
je cu_cr
cmp rax 128
jae cu_slow
mov rcx 1
mov rdx rsi
inc rdx
cmp rdx r13
jge cu_ret
movzx rdx [rsi+1]
cmp rdx 128
jb cu_ret
jmp cu_slow
; CR+LF عنقود واحد، وغير هيك CR لحالها (UAX 29: GB3 وGB4)
cu_cr:
mov rcx 1
mov rdx rsi
inc rdx
cmp rdx r13
jge cu_ret
movzx rdx [rsi+1]
cmp rdx 10
jne cu_ret
mov rcx 2
ret
; العنقود المش بسيط بنهج («ربط_عنقود»)؛ r12 النص
cu_slow:
; المسار السريع (أسخن إشي): حرف عربي أساسي وحركاته، أو ASCII قبل حرف عربي أساسي. الباقي لنهج
movzx rax [rsi]
cmp rax 128
jae cu_ar
mov rax rsi
inc rax
movzx rdx [rax]
cmp rdx 216
je cu_a1
cmp rdx 217
jne cu_nahj
movzx rdx [rax+1]
cmp rdx 138
jbe cu_one
jmp cu_nahj
cu_a1:
movzx rdx [rax+1]
cmp rdx 161
jb cu_nahj
cu_one:
mov rcx 1
ret
cu_ar:
cmp rax 216
je cu_f1
cmp rax 217
jne cu_nahj
movzx rdx [rsi+1]
cmp rdx 138
ja cu_nahj
jmp cu_marks
cu_f1:
movzx rdx [rsi+1]
cmp rdx 161
jb cu_nahj
cu_marks:
mov rax rsi
add rax 2
cu_next:
cmp rax r13
jge cu_end
movzx rdx [rax]
cmp rdx 128
jb cu_end
cmp rdx 216
je cu_n1
cmp rdx 217
jne cu_nahj
movzx rdx [rax+1]
cmp rdx 138
jbe cu_end
cmp rdx 159
ja cu_nahj
add rax 2
jmp cu_next
cu_n1:
movzx rdx [rax+1]
cmp rdx 161
jb cu_nahj
cu_end:
sub rax rsi
mov rcx rax
ret
cu_nahj:
mov rax r12
mov rdx 3
mov r8 rsi
sub r8 r12
sub r8 8
mov r9 1
call nm_cluster
add rax r12
add rax 8
sub rax rsi
mov rcx rax
cu_ret:
ret

; «عنصر» و«أول» و«آخر» على نص: الأسكي بايت لكل حرف (CR+LF حرفين، متل المحرك)، وغيره متل «حروف»
rt_chars_ix:
lea rsi [rax+8]
mov rcx rsi
add rcx [rax]
cx_scan:
cmp rsi rcx
jge cx_ascii
movzx rdx [rsi]
cmp rdx 128
jae rt_chars
inc rsi
jmp cx_scan
cx_ascii:
mov r12 rax
mov rcx [rax]
call rt_list_new
mov rbx rax
lea rsi [r12+8]
mov r13 rsi
add r13 [r12]
cx_loop:
cmp rsi r13
jge ch_done
mov r14 1
mov rcx 16
call rt_alloc_raw
mov [rax] r14
lea rdi [rax+8]
mov rcx r14
db f3 a4
mov r8 rax
mov r9 3
call rt_push
jmp cx_loop
; rax نص -> قائمة حروفه (عناقيد: CR+LF واحد)
rt_chars:
mov r12 rax
mov rcx [rax]
call rt_list_new
mov rbx rax
lea rsi [r12+8]
mov r13 rsi
add r13 [r12]
ch_loop:
cmp rsi r13
jge ch_done
call rt_cluster
mov r14 rcx
; الحجم حسب الحرف: العنقود الطويل (حركات كثيرة، أعلام وسوم) أكبر من أي حجم ثابت
add rcx 8
call rt_alloc_raw
mov [rax] r14
lea rdi [rax+8]
mov rcx r14
db f3 a4
mov r8 rax
mov r9 3
call rt_push
jmp ch_loop
ch_done:
mov rax rbx
mov rdx 5
ret

rt_len:
mov r12 rax
cmp rdx 5
je nm_len_list
cmp rdx 6
je len_dict
cmp rdx 3
jne die_type
lea rsi [rax+8]
mov r13 rsi
add r13 [rax]
; متل المحرك: النص الأسكي بايت لكل حرف (CR+LF حرفين)، وغيره عناقيد (CR+LF واحد)
mov rcx rsi
len_asc:
cmp rcx r13
jge len_ascii
movzx rdx [rcx]
cmp rdx 128
jae len_uni
inc rcx
jmp len_asc
len_ascii:
mov rax [rax]
mov rdx 1
ret
len_uni:
mov r14 0
len_loop:
cmp rsi r13
jge len_done
call rt_cluster
add rsi rcx
inc r14
jmp len_loop
len_done:
mov rax r14
mov rdx 1
ret
len_dict:
mov rax [rax]
shr rax 1
mov rdx 1
ret

; r10 الموقع (من 1 لعدد العناصر، وغيره X005)، rcx العدد -> r10 من صفر («ربط_موقع»). بيحفظ rax وrdx لـ«ضع»
rt_bounds:
mov [g_text] 0
push rax
push rdx
mov rax r10
mov rdx 1
mov r8 rcx
mov r9 1
call nm_bounds
mov r10 rax
pop rdx
pop rax
ret
nm_bounds:
push r15
lea r15 [ن_ربط_موقع]
jmp br_go

; «آخر»: الموقع هو العدد (ما في عدّ من الآخر بالسالب)، فيمرّ بنفس «rt_index»
rt_last:
push rax
push rdx
call rt_len
mov r8 rax
cmp r8 0
jne last_go
mov r8 1
last_go:
pop rdx
pop rax
mov r9 1
jmp rt_index

; المسار السريع: قائمة وموقع صحيح من 1 لطولها -> تحميل مباشر بلا نداء لنهج.
; الموقع الغلط (صفر أو سالب أو برّا) والنصوص بالطريق العام تحت (نفس الرسائل)
rt_index:
cmp rdx 5
jne ix_slow
cmp r9 1
jne ix_slow
mov rcx r8
dec rcx
cmp rcx [rax]
jae ix_slow
shl rcx 4
add rcx [rax+16]
mov rax [rcx]
mov rdx [rcx+8]
ret
ix_slow:
mov [g_text] 0
cmp r9 1
jne die_type
cmp rdx 5
je ix_list
cmp rdx 3
jne die_type
mov [g_text] 1
push r8
call rt_chars_ix
pop r8
ix_list:
mov rdx 5
mov r9 1
push r15
lea r15 [ن_ربط_عنصر]
jmp br_go

; rbx القائمة، rax:rdx القيمة، r8:r9 الموقع
rt_put:
cmp r9 1
jne die_type
mov r10 r8
mov rcx [rbx]
call rt_bounds
shl r10 4
add r10 [rbx+16]
mov [r10] rax
mov [r10+8] rdx
ret

; rbx القائمة، rax:rdx الموقع -> العنصر المحذوف
rt_delete:
cmp rdx 1
jne die_type
mov r8 rax
mov r9 rdx
mov rax rbx
mov rdx 5
push r15
lea r15 [ن_ربط_احذف_موقع]
jmp br_go

; «احذف»: rbx الحاوية، r15 نوعها، rax:rdx الموقع أو المفتاح -> المحذوف
rt_remove:
cmp r15 5
je rt_delete
cmp r15 6
jne die_type
mov r8 rax
mov r9 rdx
mov [g_b] rax
mov [g_bt] rdx
call rt_find
test rax rax
je die_key
mov r8 rax
mov r9 1
mov rax rbx
mov rdx 5
push r15
lea r15 [ن_ربط_احذف_زوج]
jmp br_go

; rax:rdx العنصر، r8:r9 الحاوية
rt_contains:
cmp r9 6
je co_dict
cmp r9 5
je co_list
cmp r9 3
je co_str
jmp die_type
co_list:
push r15
lea r15 [ن_ربط_ضمن_قائمة]
jmp br_go

; «لكل» على متغير ما بيتغيّر: القائمة نفسها بلا نسخة
rt_iter_ro:
cmp rdx 5
je it_ret
rt_iter:
cmp rdx 6
je rt_keys
cmp rdx 5
je rt_clone
cmp rdx 3
je rt_chars
jmp die_type
it_ret:
ret

rt_sum:
jmp nm_sum

; «أكبر» و«أصغر» («ربط_طرف»): الوسيط التاني منطقي
rt_max:
mov r8 1
mov r9 2
jmp nm_extreme
rt_min:
mov r8 0
mov r9 2
nm_extreme:
push r15
lea r15 [ن_ربط_طرف]
jmp br_go

; rbx القائمة
rt_sort:
mov rax rbx
mov rdx 5
push r15
lea r15 [ن_ربط_ترتيب_قائمة]
jmp br_go
rt_reverse:
mov rax rbx
mov rdx 5
push r15
lea r15 [ن_ربط_اعكس]
jmp br_go

; «معكوسة»: rax:rdx قائمة أو نص -> جديد
rt_reversed:
cmp rdx 3
je rv_str
cmp rdx 5
jne die_u_list
call rt_clone
push rax
mov rbx rax
call rt_reverse
pop rax
mov rdx 5
ret
rv_str:
call rt_chars
push rax
mov rbx rax
call rt_reverse
mov rcx 8
call rt_alloc_raw
mov r8 rax
mov r9 3
pop rax
mov rdx 5
jmp rt_join

; rax:rdx قائمة نصوص، r8:r9 الفاصل
rt_join:
cmp rdx 5
jne die_type
cmp r9 3
jne die_type
mov r12 rax
mov r13 r8
mov [g_fmt_pos] 0
mov r14 0
jn_loop:
cmp r14 [r12]
jge rt_from_fmt
test r14 r14
je jn_elem
mov rsi r13
call rt_fmt_lit
jn_elem:
mov rcx r14
shl rcx 4
add rcx [r12+16]
cmp [rcx+8] 3
jne jn_value
mov rsi [rcx]
call rt_fmt_lit
jmp jn_next
; متل المحرك: غير النص بينضم بشكل طباعته
jn_value:
push r12
push r13
push r14
push r14
mov rax [rcx]
mov rdx [rcx+8]
call rt_fmt
pop r14
pop r14
pop r13
pop r12
jn_next:
inc r14
jmp jn_loop


; ---- القواميس ----  الأزواج بترتيب الإدخال، ولما تزيد عن 8 بينبني فهرس تجزئة [الخانة+1]
; rbx القاموس، r8:r9 المفتاح -> rax عنوان الزوج أو 0
rt_find:
cmp r9 1
je df_ok
cmp r9 2
je df_ok
cmp r9 3
je df_ok
cmp r9 8
jne die_u_key
df_ok:
; آخر خانة لقيناها: «يحتوي» وبعدها «قيمة» و«ضع» بنفس المفتاح ما بيعيدوا التجزئة. إذا الخانة فيها
; نفس المفتاح (نفس البايتات ونفس النوع) فهي زوجه، من أي قاموس كانت: المفاتيح ما بتتكرر
mov rcx [g_hint]
cmp rcx [rbx]
jge df_search
shl rcx 4
add rcx [rbx+16]
cmp [rcx] r8
jne df_search
cmp [rcx+8] r9
jne df_search
mov rax rcx
ret
df_search:
cmp [rbx] 16
jg df_hashed
mov r15 [rbx+16]
mov r14 [rbx]
mov r12 0
push r8
push r9
df_loop:
cmp r12 r14
jge df_none
mov rcx r12
shl rcx 4
add rcx r15
mov r13 rcx
mov rax [rcx]
mov rdx [rcx+8]
mov r8 [rsp+8]
mov r9 [rsp]
call rt_eq
test rax rax
jne df_found
add r12 2
jmp df_loop
df_found:
add rsp 16
mov rax r13
sub rax [rbx+16]
shr rax 4
mov [g_hint] rax
mov rax r13
ret
df_none:
add rsp 16
mov rax 0
ret
df_hashed:
cmp [rbx+24] 0
jne df_probe
push r8
push r9
call rt_reindex
pop r9
pop r8
df_probe:
push r8
push r9
call rt_hash
and rax [rbx+32]
mov r12 rax
df_step:
mov rax r12
shl rax 3
add rax [rbx+24]
mov r14 [rax]
cmp r14 0
je df_none
dec r14
shl r14 4
add r14 [rbx+16]
mov r13 r14
mov rax [r13]
mov rdx [r13+8]
mov r8 [rsp+8]
mov r9 [rsp]
call rt_eq
test rax rax
jne df_found
inc r12
and r12 [rbx+32]
jmp df_step

; r8:r9 المفتاح -> rax (بيخرّب rcx وrdx وrsi وr10)
rt_hash:
cmp r9 3
je hs_str
cmp r9 8
je hs_big
mov rax r8
mov rcx -7046029254386353131
imul rax rcx
shr rax 32
ret
hs_str:
mov rax -3750763034362895579
mov rsi r8
mov rcx [rsi]
add rsi 8
mov r10 1099511628211
; 8 بايتات بالخطوة، والباقي بايت بايت
hs_word:
cmp rcx 8
jb hs_loop
xor rax [rsi]
imul rax r10
mov rdx rax
shr rdx 29
xor rax rdx
add rsi 8
sub rcx 8
jmp hs_word
hs_loop:
test rcx rcx
je hs_done
movzx rdx [rsi]
xor rax rdx
imul rax r10
inc rsi
dec rcx
jmp hs_loop
hs_done:
shr rax 16
ret
; الكبير: [الإشارة][الأطراف] — التجزئة من المحتوى مش من العنوان
hs_big:
mov rax [r8]
mov rsi [r8+8]
mov rcx [rsi]
mov r10 1099511628211
hb_loop:
test rcx rcx
je hs_done
add rsi 8
xor rax [rsi]
imul rax r10
dec rcx
jmp hb_loop

; الفهرس بنهج («x64_قواميس.nahj»). rbx القاموس
rt_reindex:
mov rax rbx
mov rdx 5
push r15
lea r15 [ن_ربط_ابن_الفهرس]
jmp br_go

; rbx القاموس، r14 خانة المفتاح: بتنضاف للفهرس
rt_insert:
mov rax rbx
mov rdx 5
mov r8 r14
mov r9 1
push r15
lea r15 [ن_ربط_أدخل_بالفهرس]
jmp br_go

; «خام_تجزئة مفتاح مع قناع» -> خانة البداية بالفهرس
خام_تجزئة:
push r8
mov r8 rax
mov r9 rdx
call rt_hash
pop rcx
and rax rcx
mov rdx 1
ret
; «خام_كتلة_أرقام ن»: ذاكرة مصفّرة ما بيمسحها الجامع
خام_كتلة_أرقام:
mov rcx rax
call rt_alloc_raw
mov rdx 1
ret

; «ضع»: rbx الحاوية، r15 نوعها، rax:rdx القيمة، r8:r9 الموقع أو المفتاح
rt_store:
cmp r15 5
je rt_put
cmp r15 6
jne die_type
push rdx
push rax
push r9
push r8
call rt_find
pop r8
pop r9
test rax rax
je ds_new
pop r8
pop r9
mov [rax+16] r8
mov [rax+24] r9
ret
ds_new:
call rt_push
pop r8
pop r9
call rt_push
cmp [rbx+24] 0
je ds_done
mov rax [rbx]
cmp rax [rbx+32]
jle ds_add
mov [rbx+24] 0
ds_done:
ret
ds_add:
mov r14 rax
sub r14 2
jmp rt_insert

; rax:rdx القاموس، r8:r9 المفتاح
rt_value:
cmp rdx 6
jne die_type
mov [g_b] r8
mov [g_bt] r9
mov rbx rax
call rt_find
test rax rax
je die_key
mov rdx [rax+24]
mov rax [rax+16]
ret

co_str:
push rax
push rdx
mov rax r8
mov rdx r9
pop r9
pop r8
jmp has_str
co_dict:
mov rbx r8
mov r8 rax
mov r9 rdx
call rt_find
mov rdx 2
test rax rax
je co_dict_end
mov rax 1
co_dict_end:
ret

rt_keys:
mov r8 0
jmp dk_go
rt_values:
mov r8 1
dk_go:
cmp rdx 6
jne die_type
mov r9 1
push r15
lea r15 [ن_ربط_أجزاء_القاموس]
jmp br_go

; ---- قسّم ----
rt_split:
cmp rdx 3
jne die_type
cmp r9 3
jne die_type
mov r12 rax
mov r15 r8
cmp [r15] 0
je rt_chars
mov rcx 4
call rt_list_new
mov rbx rax
mov r14 0
mov r13 0
sp_loop:
mov rax r13
add rax [r15]
cmp rax [r12]
jg sp_tail
mov rcx [r15]
lea rsi [r12+8]
add rsi r13
lea rdi [r15+8]
sp_cmp:
movzx rax [rsi]
movzx rdx [rdi]
cmp rax rdx
jne sp_next
inc rsi
inc rdi
dec rcx
jnz sp_cmp
lea rdi [r12+8]
add rdi [r12]
call rt_followed
test rax rax
jne sp_cut
; والمطابقة لازم تبلّش بأول حرف: أول النص أو بين بايتين أسكي حدّ أكيد
test r13 r13
je sp_take
lea rsi [r12+8]
add rsi r13
movzx rax [rsi]
cmp rax 128
jae sp_wide
sp_prev:
movzx rax [rsi-1]
cmp rax 128
jb sp_take
; أسكي بعد حرف عربي (D9 xx، أو D8 86 وطالع: مش سابقة) حدّ أكيد
cmp r13 2
jl sp_front
movzx rax [rsi-2]
cmp rax 217
je sp_take
cmp rax 216
jne sp_front
movzx rax [rsi-1]
cmp rax 134
jb sp_front
jmp sp_take
; وحرف عربي أساسي (U+0621–064A) بعد أسكي حدّ أكيد
sp_wide:
; «،» و«؛» و«؟»: متل الأسكي (حدّ إلا بعد سابقة)
cmp rax 216
jne sp_letter
movzx rax [rsi+1]
cmp rax 140
je sp_prev
cmp rax 155
je sp_prev
cmp rax 159
je sp_prev
sp_letter:
movzx rax [rsi-1]
cmp rax 128
jae sp_front
movzx rax [rsi]
cmp rax 217
je sp_low
cmp rax 216
jne sp_front
movzx rax [rsi+1]
cmp rax 161
jb sp_front
jmp sp_take
sp_low:
movzx rax [rsi+1]
cmp rax 138
ja sp_front
jmp sp_take
sp_front:
call rt_followed
test rax rax
je sp_take
; مطابقة بنص حرف: بتنحسب بس إذا الفاصل نفسه أوله علامة تركيب (متل المحرك)
sp_cut:
mov rax r15
mov rdx 3
call nm_mark_sep
test rax rax
je sp_next
sp_take:
call rt_piece
add r13 [r15]
mov r14 r13
jmp sp_loop
sp_next:
inc r13
jmp sp_loop
sp_tail:
mov r13 [r12]
call rt_piece
mov rax rbx
mov rdx 5
ret
; يضيف للقائمة rbx القطعة من r14 لـr13 من النص r12
rt_piece:
mov rcx r13
sub rcx r14
add rcx 8
call rt_alloc_raw
mov rcx r13
sub rcx r14
mov [rax] rcx
lea rsi [r12+8]
add rsi r14
lea rdi [rax+8]
db f3 a4
mov r8 rax
mov r9 3
jmp rt_push

; ---- دوال النصوص ----  كلها على الجزء البسيط من الحروف (بايتات = حروف)
; rax:rdx النص، r8:r9 القطعة. بيفحص النوع: r12 النص، r15 القطعة
rt_two_strings:
cmp rdx 3
jne die_type
cmp r9 3
jne die_type
mov r12 rax
mov r15 r8
ret

; rsi أول بايت بعد المطابقة، rdi آخر النص -> rax 1 إذا بعدها علامة تركيب (فالمطابقة بنص عنقود)
rt_followed:
mov rax r12
mov rdx 3
mov r8 rsi
sub r8 r12
sub r8 8
mov r9 1
jmp nm_followed

; rsi وrdi، rcx الطول -> rax 1 إذا متساويين
rt_bytes_eq:
mov rax 1
be_word:
cmp rcx 8
jb be_loop
mov rdx [rsi]
cmp rdx [rdi]
jne be_no
add rsi 8
add rdi 8
sub rcx 8
jmp be_word
be_loop:
test rcx rcx
je be_done
movzx rdx [rsi]
movzx r8 [rdi]
cmp rdx r8
jne be_no
inc rsi
inc rdi
dec rcx
jmp be_loop
be_no:
mov rax 0
be_done:
mov rdx 2
ret

str_false:
mov rax 0
mov rdx 2
ret

; «يحتوي»: على قائمة عنصر، وعلى نص قطعة (غير فاضية)
rt_has:
cmp rdx 6
je has_swap
cmp rdx 5
jne has_str
has_swap:
push rax
push rdx
mov rax r8
mov rdx r9
pop r9
pop r8
jmp rt_contains
has_str:
; القطعة الفاضية موجودة بكل نص
cmp rdx 3
jne die_type
cmp r9 3
jne die_type
cmp [r8] 0
jne has_split
mov rax 1
mov rdx 2
ret
has_split:
call rt_split
mov rcx [rax]
mov rax 0
mov rdx 2
cmp rcx 1
jle has_done
mov rax 1
has_done:
ret

; «استبدل»: [rsp+8] القديم والجديد بيجهّزهم المولّد: rax:rdx النص، r8:r9 القديم، r10:r11 الجديد
rt_replace:
; القديم الفاضي: النص متل ما هو
cmp r9 3
jne rp_go
cmp [r8] 0
jne rp_go
cmp rdx 3
jne die_type
cmp r11 3
jne die_type
ret
rp_go:
push r11
push r10
call rt_split
pop r8
pop r9
jmp rt_join

rt_lines:
cmp rdx 3
jne die_type
lea r8 [s_newline]
mov r9 3
call rt_split
; «str::lines»: السطر اللي كان بعده LF بتنشال CR من آخره (آخر قطعة ما بعدها إشي فبتضل)
mov rsi [rax+16]
mov rcx [rax]
dec rcx
li_cr:
test rcx rcx
jle li_tail
mov rdx [rsi]
cmp [rdx] 0
je li_next
mov r8 rdx
add r8 [rdx]
movzx rdx [r8+7]
cmp rdx 13
jne li_next
mov rdx [rsi]
dec [rdx]
li_next:
add rsi 16
dec rcx
jmp li_cr
li_tail:
mov rdx 5
mov rcx [rax]
dec rcx
shl rcx 4
add rcx [rax+16]
mov rcx [rcx]
cmp [rcx] 0
jne li_done
dec [rax]
li_done:
ret

; «نظف»: فراغ وتاب وسطر جديد (9 لـ12 و32) من الطرفين
rt_trim:
push r15
lea r15 [ن_ربط_نظف]
jmp br_go

rt_chr:
push r15
lea r15 [ن_ربط_حرف_الرقم]
jmp br_go

rt_ord:
push r15
lea r15 [ن_ربط_رقم_الحرف]
jmp br_go

rt_wait:
cmp rdx 1
jne die_type
push r15
lea r15 [ن_ربط_انتظر]
jmp br_go

; محاكاة الأردوينو: rax:rdx رقم المنفذ
rt_pin_mode:
cmp rdx 1
jne die_type
push r15
lea r15 [ن_ربط_منفذ_وضع]
jmp br_go

; r8 المستوى (0 أو 1). المنافذ المحفوظة 0..255
rt_pin_write:
cmp rdx 1
jne die_type
cmp rax 255
ja die_u_pin
mov r10 rax
shl r10 3
lea rcx [g_pins]
add rcx r10
mov [rcx] r8
push r15
lea r15 [ن_ربط_منفذ_كتابة]
jmp br_go

rt_pin_read:
cmp rdx 1
jne die_type
cmp rax 255
ja die_u_pin
shl rax 3
lea rcx [g_pins]
add rcx rax
mov rax [rcx]
mov rdx 1
ret

; «خيار» (علم 2 أو 3) بيروح لنهج بنوع 10
rt_typename:
cmp rdx 9
jne tn_go
mov rcx [rax+16]
cmp [rcx] 2
jb tn_go
mov rdx 10
tn_go:
push r15
lea r15 [ن_ربط_نوع_القيمة]
jmp br_go


; كل stdin كنص واحد، و«\r\n» بتصير «\n»
rt_read_all:
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
mov rcx -10
calli iat_GetStdHandle
mov rbx rax
mov rsp rbp
pop rbp
call rt_read_handle
call rt_stdin_bom
jmp rt_crlf_from

; rbx المقبض -> البايتات بـfmtbuf وطولها g_fmt_pos؛ rax 1 إذا ReadFile رجّع فشل
rt_read_handle:
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
mov [g_fmt_pos] 0
rd_loop:
mov rax [g_fmt_pos]
cmp rax 33000000
jg die_mem
mov rcx rbx
lea rdx [fmtbuf]
add rdx rax
mov r8 65536
lea r9 [g_written]
mov [g_written] 0
mov [rsp+32] 0
calli iat_ReadFile
db 85 c0
je rd_fail
mov rax [g_written]
cmp rax 0
je rd_done
add [g_fmt_pos] rax
jmp rd_loop
rd_fail:
mov rax 1
jmp rd_ret
rd_done:
mov rax 0
rd_ret:
mov rsp rbp
pop rbp
ret

; بنفحص BOM مرة وحدة بس بأول stdin
rt_stdin_bom:
lea rsi [fmtbuf]
cmp [g_in_started] 0
jne bom_done
mov [g_in_started] 1

; rsi أول بايت في fmtbuf، بيتقدّم بعد BOM إذا موجود
rt_skip_bom:
cmp [g_fmt_pos] 3
jl bom_done
movzx rax [rsi]
cmp rax 239
jne bom_done
movzx rax [rsi+1]
cmp rax 187
jne bom_done
movzx rax [rsi+2]
cmp rax 191
jne bom_done
add rsi 3
bom_done:
ret

; fmtbuf -> نص نهج بـrax. «rt_crlf_from»: rsi أول بايت (لتخطي BOM)
rt_crlf:
lea rsi [fmtbuf]
rt_crlf_from:
lea rdi [fmtbuf]
mov r8 rdi
add r8 [g_fmt_pos]
cr_loop:
cmp rsi r8
jge cr_done
movzx rax [rsi]
inc rsi
cmp rax 13
jne cr_keep
cmp rsi r8
jge cr_keep
movzx rdx [rsi]
cmp rdx 10
je cr_loop
cr_keep:
movb [rdi] al
inc rdi
jmp cr_loop
cr_done:
lea rax [fmtbuf]
sub rdi rax
mov [g_fmt_pos] rdi
jmp rt_from_fmt

; ---- للمترجم المستقل («خام_مترجم_*»): سطر الأوامر، قراءة ملف، كتابة ملف، فشل ----
; سطر الأوامر كنص UTF-8. من هون ورايح «اطبع» بتروح على stderr
rt_cmdline:
mov rax [g_stderr]
mov [g_stdout] rax
mov [g_compiler] 1
push rbp
mov rbp rsp
and rsp -16
sub rsp 64
calli iat_GetCommandLineW
mov r8 rax
mov rcx 65001
mov rdx 0
mov r9 -1
lea rax [fmtbuf]
mov [rsp+32] rax
mov [rsp+40] 1000000
mov [rsp+48] 0
mov [rsp+56] 0
calli iat_WideCharToMultiByte
shl rax 32
shr rax 32
dec rax
mov [g_fmt_pos] rax
mov rsp rbp
pop rbp
jmp rt_from_fmt

; rax نص مسار، rbx مخزن UTF-16 -> مكتوب ومنتهي بصفر
rt_wide:
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
mov rsi rax
mov rcx 65001
mov rdx 0
lea r8 [rsi+8]
mov r9 [rsi]
mov [rsp+32] rbx
mov [rsp+40] 32767
calli iat_MultiByteToWideChar
shl rax 32
shr rax 32
add rax rax
movb [rbx+rax] 0
movb [rbx+rax+1] 0
mov rsp rbp
pop rbp
ret

; rax نص الرسالة: على stderr وخروج 1
rt_fail:
mov [g_path] rax
lea rsi [c_empty]
; rsi رسالة ثابتة، وبعدها النص [g_path]، وخروج 1
rt_fail_path:
push rsi
call rt_flush
pop rsi
mov rcx [g_stderr]
mov r8 [rsi]
lea rdx [rsi+8]
call rt_writefile
mov rsi [g_path]
mov rcx [g_stderr]
mov r8 [rsi]
lea rdx [rsi+8]
call rt_writefile
mov rcx [g_stderr]
lea rdx [c_nl]
mov r8 1
call rt_writefile
mov rcx 1
jmp rt_exit

; rax مسار -> محتوى الملف نص (UTF-8 صالح، بلا BOM، «\r\n» -> «\n»)
rt_file_read:
mov [g_path] rax
lea rbx [wpath]
call rt_wide
push rbp
mov rbp rsp
and rsp -16
sub rsp 64
lea rcx [wpath]
mov rdx 2147483648
mov r8 1
mov r9 0
mov [rsp+32] 3
mov [rsp+40] 128
mov [rsp+48] 0
calli iat_CreateFileW
mov rsp rbp
pop rbp
cmp rax -1
je fr_open
mov [g_file] rax
mov rbx rax
call rt_read_handle
test rax rax
jne fr_read
call rt_close
cmp [g_fmt_pos] 0
je rt_crlf
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
mov rcx 65001
mov rdx 8
lea r8 [fmtbuf]
mov r9 [g_fmt_pos]
mov [rsp+32] 0
mov [rsp+40] 0
calli iat_MultiByteToWideChar
db 85 c0
mov rsp rbp
pop rbp
je fr_utf8
lea rsi [fmtbuf]
call rt_skip_bom
jmp rt_crlf_from
fr_open:
lea rsi [s_cm_open]
jmp rt_fail_path
fr_read:
lea rsi [s_cm_read]
jmp rt_fail_path
fr_utf8:
lea rsi [s_cm_utf8]
jmp rt_fail_path

; rax مسار -> منطقي: الملف موجود وبينفتح للقراءة («خام_مترجم_موجود»)
rt_file_exists:
mov [g_path] rax
lea rbx [wpath]
call rt_wide
push rbp
mov rbp rsp
and rsp -16
sub rsp 64
lea rcx [wpath]
mov rdx 2147483648
mov r8 1
mov r9 0
mov [rsp+32] 3
mov [rsp+40] 128
mov [rsp+48] 0
calli iat_CreateFileW
mov rsp rbp
pop rbp
cmp rax -1
je fx_no
mov [g_file] rax
call rt_close
mov rax 1
mov rdx 2
ret
fx_no:
mov rax 0
mov rdx 2
ret

; يسكّر [g_file] -> rax 0 إذا فشل
rt_close:
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
mov rcx [g_file]
calli iat_CloseHandle
shl rax 32
shr rax 32
mov rsp rbp
pop rbp
ret

; rax نص ست عشري (حروف صغيرة) -> نص بالبايتات نفسها
rt_unhex:
mov r12 rax
mov r13 [r12]
shr r13 1
mov rcx r13
add rcx 8
call rt_alloc_raw
mov [rax] r13
lea rsi [r12+8]
lea rdi [rax+8]
hx_loop:
cmp r13 0
je hx_done
movzx rcx [rsi]
sub rcx 48
cmp rcx 9
jle hx_high
sub rcx 39
hx_high:
movzx rdx [rsi+1]
sub rdx 48
cmp rdx 9
jle hx_low
sub rdx 39
hx_low:
shl rcx 4
add rcx rdx
movb [rdi] cl
add rsi 2
inc rdi
dec r13
jmp hx_loop
hx_done:
mov rdx 3
ret

; rax قائمة [مسار مؤقت، مسار الناتج، البايتات]: كتابة كاملة بالمؤقت وبعدها نقله فوق الناتج، أو ولا إشي
rt_file_write:
mov rsi [rax+16]
mov rax [rsi+16]
mov [g_path] rax
mov rax [rsi+32]
mov [g_data] rax
mov rax [rsi]
lea rbx [wtemp]
call rt_wide
mov rax [g_path]
lea rbx [wpath]
call rt_wide
push rbp
mov rbp rsp
and rsp -16
sub rsp 64
lea rcx [wtemp]
mov rdx 1073741824
mov r8 0
mov r9 0
mov [rsp+32] 2
mov [rsp+40] 128
mov [rsp+48] 0
calli iat_CreateFileW
mov rsp rbp
pop rbp
cmp rax -1
je fw_create
mov [g_file] rax
mov rcx rax
mov rsi [g_data]
lea rdx [rsi+8]
mov r8 [rsi]
call rt_writefile
mov r15 rdi
call rt_close
test rax rax
je fw_write
cmp r15 0
jg fw_write
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
lea rcx [wtemp]
lea rdx [wpath]
mov r8 9
calli iat_MoveFileExW
db 85 c0
mov rsp rbp
pop rbp
je fw_move
mov rax 0
mov rdx 4
ret
fw_create:
lea rsi [s_cm_create]
jmp rt_fail_path
fw_write:
call rt_delete_temp
lea rsi [s_cm_write]
jmp rt_fail_path
fw_move:
call rt_delete_temp
lea rsi [s_cm_move]
jmp rt_fail_path
rt_delete_temp:
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
lea rcx [wtemp]
calli iat_DeleteFileW
mov rsp rbp
pop rbp
ret

;;DATA
align 8
imp_dir:
rva ilt
dd 0 0
rva dllname
rva iat
dd 0 0 0 0 0
align 8
ilt:
rva64 hn_gsh
rva64 hn_wf
rva64 hn_ep
rva64 hn_va
rva64 hn_rf
rva64 hn_gcl
rva64 hn_cfw
rva64 hn_ch
rva64 hn_mfe
rva64 hn_dfw
rva64 hn_m2w
rva64 hn_w2m
rva64 hn_gcm
rva64 hn_rcw
rva64 hn_wcw
rva64 hn_gft
rva64 hn_scch
rva64 hn_slp
dq 0
iat:
iat_GetStdHandle:
rva64 hn_gsh
iat_WriteFile:
rva64 hn_wf
iat_ExitProcess:
rva64 hn_ep
iat_VirtualAlloc:
rva64 hn_va
iat_ReadFile:
rva64 hn_rf
iat_GetCommandLineW:
rva64 hn_gcl
iat_CreateFileW:
rva64 hn_cfw
iat_CloseHandle:
rva64 hn_ch
iat_MoveFileExW:
rva64 hn_mfe
iat_DeleteFileW:
rva64 hn_dfw
iat_MultiByteToWideChar:
rva64 hn_m2w
iat_WideCharToMultiByte:
rva64 hn_w2m
iat_GetConsoleMode:
rva64 hn_gcm
iat_ReadConsoleW:
rva64 hn_rcw
iat_WriteConsoleW:
rva64 hn_wcw
iat_GetFileType:
rva64 hn_gft
iat_SetConsoleCtrlHandler:
rva64 hn_scch
iat_Sleep:
rva64 hn_slp
dq 0
dllname:
db 6b 65 72 6e 65 6c 33 32 2e 64 6c 6c 00
align 2
hn_gft:
dw 0
db 47 65 74 46 69 6c 65 54 79 70 65 00
align 2
hn_scch:
dw 0
db 53 65 74 43 6f 6e 73 6f 6c 65 43 74 72 6c 48 61 6e 64 6c 65 72 00
align 2
hn_slp:
dw 0
db 53 6c 65 65 70 00
align 2
hn_gcm:
dw 0
db 47 65 74 43 6f 6e 73 6f 6c 65 4d 6f 64 65 00
align 2
hn_rcw:
dw 0
db 52 65 61 64 43 6f 6e 73 6f 6c 65 57 00
align 2
hn_wcw:
dw 0
db 57 72 69 74 65 43 6f 6e 73 6f 6c 65 57 00
align 2
hn_gsh:
dw 0
db 47 65 74 53 74 64 48 61 6e 64 6c 65 00
align 2
hn_wf:
dw 0
db 57 72 69 74 65 46 69 6c 65 00
align 2
hn_ep:
dw 0
db 45 78 69 74 50 72 6f 63 65 73 73 00
align 2
hn_va:
dw 0
db 56 69 72 74 75 61 6c 41 6c 6c 6f 63 00
align 2
hn_rf:
dw 0
db 52 65 61 64 46 69 6c 65 00
align 2
hn_gcl:
dw 0
db 47 65 74 43 6f 6d 6d 61 6e 64 4c 69 6e 65 57 00
align 2
hn_cfw:
dw 0
db 43 72 65 61 74 65 46 69 6c 65 57 00
align 2
hn_ch:
dw 0
db 43 6c 6f 73 65 48 61 6e 64 6c 65 00
align 2
hn_mfe:
dw 0
db 4d 6f 76 65 46 69 6c 65 45 78 57 00
align 2
hn_dfw:
dw 0
db 44 65 6c 65 74 65 46 69 6c 65 57 00
align 2
hn_m2w:
dw 0
db 4d 75 6c 74 69 42 79 74 65 54 6f 57 69 64 65 43 68 61 72 00
align 2
hn_w2m:
dw 0
db 57 69 64 65 43 68 61 72 54 6f 4d 75 6c 74 69 42 79 74 65 00
align 8
c_nl:
db 0a
c_sp:
db 20
align 8
c_empty:
dq 0
res g_compiler 8
res g_site 8
res g_op 8
res g_text 8
res g_path 8
res g_file 8
res g_data 8
res wpath 65536
res wtemp 65536
res g_stdout 8
res g_stderr 8
res g_written 8
res g_conmode 8
res g_rcc 16
res g_in_started 8
res g_in_pos 8
res g_in_len 8
res inbuf 65536
res winbuf 131072
res wcon 16384
res g_out_len 8
res g_line_flush 8
res g_stop 8
res g_fmt_pos 8
res g_depth 8
res g_fn 8
res g_hint 8
res g_pins 2048
res g_nan 8
res numbuf 32
res outbuf 65536
res fmtbuf 33554432
align 8
; 0 = الجمع وقت الحاجة. ن = جمع كل ن تخصيص وسمّ بالميّت (للفحص بس؛ «فحص_جامع_x64.py» بيغيّر هالسطر)
gc_stress_every:
dq 0
res g_stack_base 8
res g_hp_base 8
res g_hp_commit 8
res g_hp_limit 8
res g_bm 8
res g_cur 8
res g_cur_start 8
res g_cur_end 8
res g_hiwater 8
res g_free 8
res g_free_big 8
res g_gray 8
res g_live 8
res g_since 8
res g_gc_count 8
res g_stress_left 8
res g_stress_now 8
; خانات المتغيرات العامة بتنحجز من المولّد بعد هالوسم، وبآخرها g_roots_end: الجامع بيمسح اللي بينهم
res g_roots_begin 0
res g_a 8
res g_at 8
res g_b 8
res g_bt 8

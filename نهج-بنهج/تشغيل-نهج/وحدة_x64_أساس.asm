; روتينات مكتبات «استخدم» (وحدات_x64.nahj). بتنضاف بس لما البرنامج يستعمل مكتبة، وغير المستعمل بينهزّ.
; اتفاقية «خام_*»: الوسيط 1 بـrax وrdx، والتاني r8 وr9؛ الرجوع rax وrdx. ممنوع تعليق بآخر السطر.
; استيرادات ucrtbase هي نفس دوال الرياضيات اللي بينادوها محرك Rust.
;;IMPORT ucrtbase log cos exp
;;IMPORT kernel32 GetEnvironmentVariableA GetSystemTimeAsFileTime QueryPerformanceCounter QueryPerformanceFrequency Sleep GetTimeZoneInformation

; ---- خطأ وقت التشغيل: الرسالة كاملة على stderr (بعد stdout المخزّن) وخروج 1 ----
خام_وحدة_خطأ:
cmp rdx 3
jne die_type
jmp rt_fail

; ---- «خادم»: تفريغ الناتج ----
خام_وحدة_فرغ:
call rt_flush
mov rax 0
mov rdx 4
ret

; «خام_وحدة_محمي ف مع س»: نداء قيمة دالة بوسيط. خطأ تشغيل جوّاها (رسالته بتنطبع متل العادة) ما بيوقف
; البرنامج: «rt_exit» (تعديل «وح_اربط») بيقفز لـ«sv_abort»، و«خام_وحدة_محمي_فشل» بتصير 1
خام_وحدة_محمي:
push rbp
push r9
push r8
mov [sv_failed] 0
mov rcx [g_depth]
mov [sv_depth] rcx
mov [sv_rsp] rsp
cmp rdx 10
jne die_type
mov rbx rax
db ff 13
mov [sv_rsp] 0
add rsp 16
pop rbp
ret
sv_abort:
mov rsp [sv_rsp]
mov [sv_rsp] 0
mov rcx [sv_depth]
mov [g_depth] rcx
mov [sv_failed] 1
add rsp 16
pop rbp
mov rax 0
mov rdx 4
ret
خام_وحدة_محمي_فشل:
mov rax [sv_failed]
mov rdx 1
ret

; ---- دوال ucrt على عشري ----
خام_وحدة_لو:
push rbp
mov rbp rsp
and rsp -16
sub rsp 32
db 66 48 0f 6e c0
calli iat_log
db 66 48 0f 7e c0
mov rsp rbp
pop rbp
mov rdx 7
ret
خام_وحدة_جتا:
push rbp
mov rbp rsp
and rsp -16
sub rsp 32
db 66 48 0f 6e c0
calli iat_cos
db 66 48 0f 7e c0
mov rsp rbp
pop rbp
mov rdx 7
ret

خام_وحدة_أس:
push rbp
mov rbp rsp
and rsp -16
sub rsp 32
db 66 48 0f 6e c0
calli iat_exp
db 66 48 0f 7e c0
mov rsp rbp
pop rbp
mov rdx 7
ret

; ---- الوقت ----
; قائمة [وصف البنية، الحقول...] -> نفس تمثيل «نوع» في x64
خام_وحدة_بنية:
cmp rdx 5
jne die_type
mov rdx 11
ret

خام_وحدة_ساعة:
push rbp
mov rbp rsp
and rsp -16
sub rsp 32
lea rcx [wt_buf]
calli iat_GetSystemTimeAsFileTime
mov rsp rbp
pop rbp
mov rax [wt_buf]
mov rdx 1
ret
خام_وحدة_عداد:
push rbp
mov rbp rsp
and rsp -16
sub rsp 32
lea rcx [wt_buf]
calli iat_QueryPerformanceCounter
mov rsp rbp
pop rbp
mov rax [wt_buf]
mov rdx 1
ret
خام_وحدة_تردد:
push rbp
mov rbp rsp
and rsp -16
sub rsp 32
lea rcx [wt_buf]
calli iat_QueryPerformanceFrequency
mov rsp rbp
pop rbp
mov rax [wt_buf]
mov rdx 1
ret
; العداد من أول نداء
خام_وحدة_مر:
mov rcx [wt_origin]
cmp rcx 0
jne wt_have
mov [wt_origin] rax
mov rcx rax
wt_have:
sub rax rcx
mov rdx 1
ret
; نوم بالمللي ثانية بعد تفريغ الناتج
خام_وحدة_نوم:
push rax
call rt_flush
pop rcx
push rbp
mov rbp rsp
and rsp -16
sub rsp 32
calli iat_Sleep
mov rsp rbp
pop rbp
mov rax 0
mov rdx 4
ret
خام_وحدة_منطقة:
push rbp
mov rbp rsp
and rsp -16
sub rsp 32
lea rcx [wt_tz]
calli iat_GetTimeZoneInformation
mov rsp rbp
pop rbp
shl rax 32
shr rax 32
mov rdx 1
ret
خام_وحدة_منطقة_بايت:
lea rcx [wt_tz]
add rcx rax
movzx rax [rcx]
mov rdx 1
ret

; ---- العشوائي: نفس xorshift المحرك («next_random»). بيخرّب rax rcx rdx ----
wh_next:
mov rax [wh_rng]
test rax rax
jne wh_have
call wh_env
cmp rdx 1
je wh_start
db 0f 31
shl rdx 32
or rax rdx
wh_start:
mov rcx -7046029254386353131
xor rax rcx
jne wh_have
mov rax 2685821657736338717
wh_have:
mov rcx rax
shr rcx 12
xor rax rcx
mov rcx rax
shl rcx 25
xor rax rcx
mov rcx rax
shr rcx 27
xor rax rcx
mov [wh_rng] rax
mov rcx 2685821657736338717
imul rax rcx
ret

; «LANG0_SEED» متل المحرك (عدد 64 بت بلا إشارة، «+» وفراغات حواليه مسموحة) -> rax القيمة وrdx = 1 إذا موجودة
wh_env:
push r8
push r9
push r10
push r11
push rbp
mov rbp rsp
and rsp -16
sub rsp 32
lea rcx [wh_env_name]
lea rdx [wh_env_buf]
mov r8 63
calli iat_GetEnvironmentVariableA
mov rsp rbp
pop rbp
mov r11 rax
cmp r11 0
je wh_env_no
cmp r11 63
jae wh_env_no
lea r8 [wh_env_buf]
mov r9 r8
add r9 r11
wh_env_lead:
cmp r8 r9
jae wh_env_no
movzx rcx [r8]
cmp rcx 32
je wh_env_skip
cmp rcx 9
jb wh_env_sign
cmp rcx 13
ja wh_env_sign
wh_env_skip:
inc r8
jmp wh_env_lead
wh_env_sign:
cmp rcx 43
jne wh_env_first
inc r8
wh_env_first:
mov rax 0
mov r10 0
wh_env_digit:
cmp r8 r9
jae wh_env_end
movzx rcx [r8]
sub rcx 48
cmp rcx 9
ja wh_env_tail
mov rdx 1844674407370955161
cmp rax rdx
ja wh_env_no
jne wh_env_fits
cmp rcx 5
ja wh_env_no
wh_env_fits:
imul rax 10
add rax rcx
mov r10 1
inc r8
jmp wh_env_digit
wh_env_tail:
cmp r8 r9
jae wh_env_end
movzx rcx [r8]
inc r8
cmp rcx 32
je wh_env_tail
cmp rcx 9
jb wh_env_no
cmp rcx 13
ja wh_env_no
jmp wh_env_tail
wh_env_end:
cmp r10 1
jne wh_env_no
mov rdx 1
jmp wh_env_out
wh_env_no:
mov rdx 0
wh_env_out:
pop r11
pop r10
pop r9
pop r8
ret
wh_env_name:
db 4c 41 4e 47 30 5f 53 45 45 44 00

; rcx = n بلا إشارة -> rax من 0 لـ n-1 بلا انحياز («below»)
wh_below:
cmp rcx 1
jbe wh_zero
mov r8 rcx
mov rax -1
mov rdx 0
div r8
mov rax rdx
inc rax
mov rdx 0
div r8
mov r9 -1
sub r9 rdx
wh_retry:
call wh_next
cmp rax r9
ja wh_retry
mov rdx 0
div r8
mov rax rdx
ret
wh_zero:
mov rax 0
ret

خام_وحدة_بذرة:
mov rcx -7046029254386353131
xor rax rcx
jne wh_seeded
mov rax 2685821657736338717
wh_seeded:
mov [wh_rng] rax
jmp wh_void
خام_وحدة_تصفير:
mov rax 0
mov [wh_rng] rax
wh_void:
mov rax 0
mov rdx 4
ret

; عشري من 0 لـ 1: أعلى 53 بت على 2^53
خام_وحدة_عشري01:
call wh_next
shr rax 11
db f2 48 0f 2a c0
mov rcx 4845873199050653696
db 66 48 0f 6e c9
db f2 0f 5e c1
db 66 48 0f 7e c0
mov rdx 7
ret

خام_وحدة_دون:
mov rcx rax
call wh_below
mov rdx 1
ret

; «خام_وحدة_بين من مع إلى»: صحيح بالمدى شامل الطرفين (طول 0 = كل الـ64 بت)
خام_وحدة_بين:
mov r10 rax
mov rcx r8
sub rcx rax
inc rcx
jne wh_range
call wh_next
jmp wh_add
wh_range:
call wh_below
wh_add:
add rax r10
mov rdx 1
ret

; «عشوائي من أ إلى ب»: نفس الشي بس بباقي القسمة المباشر (متل المحرك)
خام_وحدة_باقي_المدى:
mov r10 rax
mov r11 r8
sub r11 rax
inc r11
call wh_next
test r11 r11
je wh_add
mov rdx 0
div r11
mov rax rdx
jmp wh_add

; k من البتات العليا (k صفر بيستهلك رقم وبيرجّع صفر)
خام_وحدة_بتات_عشوائي:
mov r10 rax
call wh_next
mov r8 r10
cmp r8 0
jne wh_bits
mov r8 1
wh_bits:
mov rcx 64
sub rcx r8
db 48 d3 e8
cmp r10 0
jne wh_bits_done
mov rax 0
wh_bits_done:
mov rdx 1
ret

; «استخدم بتات» على رقمين صغار
خام_وحدة_و:
and rax r8
mov rdx 1
ret
خام_وحدة_أو:
or rax r8
mov rdx 1
ret
خام_وحدة_فنف_فرق:
xor rax r8
mov rdx 1
ret

; قائمة -> «مخزن» بالوسم المطلوب
خام_وحدة_مخزن:
mov rdx r8
ret

; «نداء_ويندوز»: rax عنوان الدالة، r8 كتلة الوسطاء ([طول] وبعدها 8 بايت لكل وسيط)، r10 عددهم.
; أول 4 بـrcx rdx r8 r9 والباقي فوق 32 بايت الظل، وrsp على 16. الناتج rax الخام
خام_وحدة_نداء:
push rbp
mov rbp rsp
mov [wh_fn] rax
mov rsi r8
mov rcx r10
mov rax rcx
cmp rax 4
jge wd_size
mov rax 4
wd_size:
add rax 1
and rax -2
shl rax 3
and rsp -16
sub rsp rax
mov rdx 0
wd_copy:
cmp rdx rcx
jge wd_load
mov rax rdx
shl rax 3
mov r8 rsi
add r8 rax
mov r9 [r8+8]
mov r8 rsp
add r8 rax
mov [r8] r9
add rdx 1
jmp wd_copy
wd_load:
mov rcx [rsp]
mov rdx [rsp+8]
mov r8 [rsp+16]
mov r9 [rsp+24]
calli wh_fn
mov rsp rbp
pop rbp
mov rdx 1
ret

; خطوة FNV: (h xor d) * الأولي
خام_وحدة_فنف:
xor rax r8
mov rcx 1099511628211
imul rax rcx
mov rdx 1
ret
; بتات العشري كصحيح
خام_وحدة_بتات:
mov rdx 1
ret
;;DATA
res wh_rng 8
res wh_fn 8
res wt_buf 8
res wt_origin 8
res wt_tz 176
res wh_env_buf 64
res sv_rsp 8
res sv_depth 8
res sv_failed 8

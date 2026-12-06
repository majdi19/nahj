; «استخدم طرفية»: روتينات ما بتنكتب بنهج. بتنضاف بس للبرنامج اللي بيستعمل المكتبة (وح_اربط).
; ممنوع تعليق بآخر السطر. «wh_tm_handler» بتناديها ويندوز بخيط تاني (Ctrl+C): بتخرّب السجلات المؤقتة بس.
;;IMPORT kernel32 GetConsoleMode SetConsoleMode SetConsoleCtrlHandler Sleep

; مرة وحدة: الكونسول بيقرا رموز ANSI، ومعالج Ctrl+C
خام_طرفية_جهز:
cmp [wh_tm_ready] 0
jne wh_tm_ready_done
mov [wh_tm_ready] 1
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
mov rcx [g_stdout]
lea rdx [wh_tm_mode]
calli iat_GetConsoleMode
db 85 c0
je wh_tm_novt
mov rdx [wh_tm_mode]
or rdx 5
mov rcx [g_stdout]
calli iat_SetConsoleMode
wh_tm_novt:
lea rcx [wh_tm_handler]
mov rdx 1
calli iat_SetConsoleCtrlHandler
mov rsp rbp
pop rbp
wh_tm_ready_done:
mov rax 0
mov rdx 4
ret

; كتابة قيمة بلا سطر جديد (بمخزن الناتج نفسه تبع «اطبع»)
خام_طرفية_اكتب:
call rt_say
mov rax 0
mov rdx 4
ret

; 1 = المؤشر مخفي، 0 = ظاهر
خام_طرفية_مخفي:
mov [wh_tm_hidden] rax
mov rax 0
mov rdx 4
ret

; آخر البرنامج (من «rt_exit»، ومعه رمز الخروج بـrcx): المؤشر بيرجع إذا ضل مخفي
wh_tm_at_exit:
cmp [wh_tm_hidden] 0
je wh_tm_exit_done
mov [wh_tm_hidden] 0
push rcx
lea rsi [wh_tm_restore]
mov rcx 10
call rt_write
pop rcx
wh_tm_exit_done:
ret

; Ctrl+C: المؤشر بيرجع (كتابة مباشرة، بلا مخزن)، والرجوع 0 بيخلي ويندوز ينهي البرنامج متل العادة
wh_tm_handler:
push rbp
mov rbp rsp
and rsp -16
sub rsp 48
cmp [wh_tm_hidden] 0
je wh_tm_handled
mov [wh_tm_hidden] 0
mov rcx [g_stdout]
lea rdx [wh_tm_restore]
mov r8 10
lea r9 [wh_tm_written]
mov [rsp+32] 0
calli iat_WriteFile
wh_tm_handled:
mov rax 0
mov rsp rbp
pop rbp
ret

; «ترتيب_العربية»: 1 = المبرمج طفّاه، 0 = تلقائي
خام_طرفية_عربي:
mov [wh_ar_off] rax
mov rax 0
mov rdx 4
ret

; «rt_flush» بيمر من هون (وح_اربط). الحالة: 0 لسا ما انفحصت، 1 متل ما هو، 2 ترتيب الشاشة، 3 للكونسول القديم
wh_ar_flush:
cmp [g_out_len] 0
je rt_flush_raw
cmp [wh_ar_off] 0
jne rt_flush_raw
cmp [wh_ar_busy] 0
jne rt_flush_raw
cmp [wh_ar_state] 1
je rt_flush_raw
mov [wh_ar_busy] 1
push rax
push rbx
push rcx
push rdx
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
cmp [wh_ar_state] 0
jne wh_ar_known
call wh_ar_call_detect
mov [wh_ar_state] rax
wh_ar_known:
cmp [wh_ar_state] 1
je wh_ar_plain
; بايتات المخزن بتصير نص، وبعدين «وح_ع_رتب»
mov rcx [g_out_len]
add rcx 8
call rt_alloc_raw
mov rcx [g_out_len]
mov [rax] rcx
lea rsi [outbuf]
lea rdi [rax+8]
db f3 a4
mov [g_out_len] 0
mov rdx 3
mov r8 0
cmp [wh_ar_state] 3
jne wh_ar_new
mov r8 1
wh_ar_new:
mov r9 2
call wh_ar_call_render
mov rcx [g_stdout]
lea rdx [rax+8]
mov r8 [rax]
call rt_writefile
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
pop rdx
pop rcx
pop rbx
pop rax
mov [wh_ar_busy] 0
ret
wh_ar_plain:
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
pop rdx
pop rcx
pop rbx
pop rax
mov [wh_ar_busy] 0
jmp rt_flush_raw
wh_ar_call_detect:
push r15
lea r15 [ar_detect_func]
jmp br_go
wh_ar_call_render:
push r15
lea r15 [ar_render_func]
jmp br_go

; متل المحرك: بترتيب الشاشة، كل سطر بيطلع لما يخلص
wh_ar_newline:
call rt_newline_raw
cmp [wh_ar_off] 0
jne wh_ar_nl_done
cmp [wh_ar_state] 1
je wh_ar_nl_done
push rax
push rcx
push rdx
push rsi
push rdi
push r8
push r9
push r10
push r11
push r12
push r13
call rt_flush
pop r13
pop r12
pop r11
pop r10
pop r9
pop r8
pop rdi
pop rsi
pop rdx
pop rcx
pop rax
wh_ar_nl_done:
ret
;;DATA
res wh_tm_ready 8
res wh_ar_state 8
res wh_ar_off 8
res wh_ar_busy 8
res wh_tm_hidden 8
res wh_tm_mode 8
res wh_tm_written 8
align 8
wh_tm_restore:
db 1b 5b 30 6d 1b 5b 3f 32 35 68
align 8

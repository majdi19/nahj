"""Random programs in the declared subset; only those lang0 runs cleanly are kept (written blind to the interpreter)."""
import random, subprocess, sys, pathlib

EXE, OUT, N = sys.argv[1], pathlib.Path(sys.argv[2]), int(sys.argv[3])
rnd = random.Random(int(sys.argv[4]) if len(sys.argv) > 4 else 1201)
WORDS = ['تفاح', 'ب', 'قلم', 'x y', '', 'سلام', 'أ,ب']


class G:
    def __init__(s):
        s.vars = {'i': [], 'f': [], 's': [], 'b': [], 'l': [], 'd': []}
        s.n = 0
        s.fns = []

    def name(s, p='م'):
        s.n += 1
        return f'{p}{s.n}'

    def var(s, t):
        return rnd.choice(s.vars[t]) if s.vars[t] else None

    def e(s, t, d=0):
        v = s.var(t)
        if v and rnd.random() < 0.45:
            return v
        if d > 2:
            return {'i': rnd.choice(['0', '1', '2', '3', '5', '7', '10', '100', '12345678901234567890']),
                    'f': rnd.choice(['0.5', '2.0', '3.14', '10.25', '0.1']), 's': f'"{rnd.choice(WORDS)}"',
                    'b': rnd.choice(['صح', 'خطأ']), 'l': '(قائمة 1 و 2 و 3)', 'd': 'قاموس فارغ'}[t]
        d += 1
        if t == 'i':
            return rnd.choice([
                lambda: f'({s.e("i", d)} + {s.e("i", d)})', lambda: f'({s.e("i", d)} - {s.e("i", d)})',
                lambda: f'({s.e("i", d)} * {rnd.randrange(9)})', lambda: f'({s.e("i", d)} // {rnd.randrange(1, 9)})',
                lambda: f'({s.e("i", d)} % {rnd.randrange(1, 9)})', lambda: f'(عدد {s.e("l", d)})',
                lambda: f'(مجموع {s.e("l", d)})', lambda: f'(مطلق {s.e("i", d)})', lambda: str(rnd.randrange(50)), lambda: f'(0 - {s.e("i", d)})', lambda: '(-7)',
                lambda: f'({s.e("i", d)} ^ {rnd.randrange(4)})', lambda: f'({s.e("i", d)} * {s.e("i", d)})',
                lambda: f'((0 - {s.e("i", d)}) // {rnd.randrange(1, 9)})', lambda: f'((0 - {s.e("i", d)}) % {rnd.randrange(1, 9)})',
                lambda: f'(صحيح {s.e("f", d)})', lambda: f'(أكبر {s.e("l", d)})', lambda: f'(أصغر {s.e("l", d)})',
            ])()
        if t == 'f':
            return rnd.choice([
                lambda: f'({s.e("f", d)} + {s.e("i", d)})', lambda: f'({s.e("f", d)} * {s.e("f", d)})',
                lambda: f'({s.e("i", d)} / {rnd.randrange(1, 9)})', lambda: f'(تقريب {s.e("f", d)} إلى {rnd.randrange(4)})',
                lambda: rnd.choice(['0.5', '2.0', '3.14', '10.25', '0.1', '1000000.5', '0.000001', '100000000000000000000.0', '(-2.5)', '(-0.0)']),
                lambda: f'(جذر (مطلق {s.e("f", d)}))', lambda: f'(عشري {s.e("i", d)})', lambda: f'({s.e("f", d)} - {s.e("f", d)})', lambda: f'(تقريب {s.e("f", d)})',
            ])()
        if t == 's':
            c = rnd.randrange(9)
            if c == 0:
                return f'({s.e("s", d)} + {s.e("s", d)})'
            if c == 5:
                return f'(نظّف "  {rnd.choice(WORDS)}  ")'
            if c == 6:
                return f'(نص {s.e(rnd.choice("ifbl"), d)})'
            if c == 7:
                return f'"مجموع {{(1 + {rnd.randrange(9)})}} و {{(عدد {s.e("l", d)})}}"'
            if c == 8:
                return f'"سطر\\n\\"{rnd.choice(WORDS)}\\" \\{{قوس\\}}"'
            if c == 1 and s.var('i'):
                return f'"{rnd.choice(WORDS)} {{{s.var("i")}}}"'
            if c == 2:
                return f'(اجمع {s.e("l", d)} مع "-")'
            if c == 3:
                return f'(استبدل {s.e("s", d)} من "ا" إلى "و")'
            return f'"{rnd.choice(WORDS)}"'
        if t == 'b':
            return rnd.choice([
                lambda: f'({s.e("i", d)} أكبر من {s.e("i", d)})', lambda: f'({s.e("i", d)} أصغر من {s.e("i", d)})',
                lambda: f'({s.e("i", d)} يساوي {s.e("i", d)})', lambda: f'({s.e("s", d)} لا يساوي {s.e("s", d)})',
                lambda: f'({s.e("b", d)} و {s.e("b", d)})', lambda: f'({s.e("b", d)} أو {s.e("b", d)})',
                lambda: f'(ليس {s.e("b", d)})', lambda: f'({s.e("i", d)} لا يزيد عن {s.e("i", d)})',
            ])()
        if t == 'l':
            c = rnd.randrange(5)
            if c == 0:
                return '(قائمة ' + ' و '.join(s.e('i', d) for _ in range(rnd.randrange(1, 5))) + ')'
            if c == 1:
                return f'(مرتبة {s.e("l", d)})'
            if c == 2:
                return f'(معكوسة {s.e("l", d)})'
            if c == 3:
                return f'(حروف {s.e("s", d)})' if rnd.random() < 0.3 else f'(قسّم {s.e("s", d)} عند " ")' if rnd.random() < 0.5 else f'(قائمة {s.e("l", d)} و {s.e("s", d)})' if rnd.random() < 0.3 else '(قائمة 5 و 5 و (-1))'
            return '(قائمة ' + ' و '.join(str(rnd.randrange(20)) for _ in range(rnd.randrange(1, 5))) + ')'
        return 'قاموس فارغ'

    def block(s, ind, depth, budget):
        out = []
        p = '    ' * ind
        for _ in range(budget):
            c = rnd.randrange(15)
            if c == 0:
                t = rnd.choice('iiifsbld')
                n = s.name()
                out.append(f'{p}ليكن {n} = {s.e(t)}')
                if ind == 0:
                    s.vars[t].append(n)
            elif c == 1:
                t = rnd.choice('iifsbl')
                v = s.var(t)
                if v:
                    out.append(f'{p}{v} = {s.e(t)}')
            elif c in (2, 3):
                extra = f' و {s.e(rnd.choice("ifsb"))}' if rnd.random() < 0.3 else ''
                out.append(f'{p}قل {s.e(rnd.choice("iifsbl"))}{extra}')
            elif c == 4 and depth < 2:
                out.append(f'{p}إذا {s.e("b")}')
                out += s.block(ind + 1, depth + 1, 2)
                if rnd.random() < 0.5:
                    out.append(f'{p}وإلا')
                    out += s.block(ind + 1, depth + 1, 2)
            elif c == 5 and depth < 2:
                n = s.name('ي')
                lo = rnd.randrange(3)
                head = rnd.choice([f'لكل {n} من {lo} إلى {lo + rnd.randrange(4)}',
                                   f'لكل {n} من {lo + 3} نزولًا إلى {lo}', f'لكل {n} في {s.e("l")}'])
                out += [p + head, f'{p}    قل {n}']
                out += s.block(ind + 1, depth + 1, 2)
                if rnd.random() < 0.2:
                    out += [f'{p}    إذا {n} أكبر من 1', f'{p}        {rnd.choice(["توقف", "تابع"])}']
            elif c == 6 and depth < 2:
                n = s.name('ع')
                out += [f'{p}ليكن {n} = 0', f'{p}طالما {n} أصغر من {rnd.randrange(1, 4)}', f'{p}    {n} = {n} + 1']
                out += s.block(ind + 1, depth + 1, 2)
            elif c == 7:
                v = s.var('l')
                if v:
                    out.append(rnd.choice([
                        f'{p}أضف {s.e("i")} إلى {v}',
                        f'{p}إذا (عدد {v}) أكبر من 0\n{p}    ضع {s.e("i")} في {v} عند 1',
                        f'{p}إذا (عدد {v}) أكبر من 0\n{p}    قل (أول {v}) و (آخر {v})',
                        f'{p}قل (يحتوي {v} على {rnd.randrange(5)})',
                        f'{p}إذا (عدد {v}) أكبر من 0\n{p}    قل (عنصر (عدد {v}) من {v})',
                    ]))
            elif c == 8:
                v = s.var('d')
                if v:
                    k = f'"{rnd.choice(["أ", "ب", "ج"])}"'
                    out.append(rnd.choice([
                        f'{p}ضع {s.e("i")} في {v} عند {k}', f'{p}إذا (يحتوي {v} على {k})\n{p}    قل (قيمة {k} من {v})',
                        f'{p}قل {v}', f'{p}قل (عدد {v})', f'{p}لكل ك{len(out)}{ind} في {v}\n{p}    قل ك{len(out)}{ind}']))
            elif c == 9 and s.fns:
                f, k = rnd.choice(s.fns)
                out.append(f'{p}قل ({f} ' + ' مع '.join(f'({s.e("i")})' for _ in range(k)) + ')')
            elif c == 10:
                out.append(f'{p}قل {s.e("l")} و {s.e("f")}')
            elif c == 12 and depth < 2:
                out.append(f'{p}كرر {rnd.randrange(4)} مرات')
                out += s.block(ind + 1, depth + 1, 2)
            elif c == 13 and depth < 2:
                n = s.name('ح')
                out += [f'{p}لكل {n} في "{rnd.choice(WORDS)}ab"', f'{p}    إذا {n} يساوي "a"', f'{p}        تابع', f'{p}    قل {n}']
            elif c == 14:
                n = s.name('ق')
                out += [f'{p}ليكن {n} = قائمة (قائمة 1 و 2) و (قائمة 3)', f'{p}ليكن {n}ب = {n}', f'{p}أضف (قائمة {s.e("i")}) إلى {n}', f'{p}قل {n} و {n}ب و (عنصر 1 من (عنصر 1 من {n}))']
            else:
                out.append(f'{p}قل {s.e("i")}')
        return out or [p + 'قل 0']

    def func(s):
        f = s.name('د')
        k = rnd.randrange(1, 4)
        ps = [s.name('و') for _ in range(k)]
        lines = [f'عرّف {f} ' + ' مع '.join(ps)]
        a = ps[0]
        if rnd.random() < 0.5:  # bounded recursion
            call = ' مع '.join([f'({a} - 1)'] + ps[1:])
            lines += [f'    إذا {a} لا يزيد عن 0 أو {a} أكبر من 12', f'        أرجع {rnd.randrange(5)}',
                      f'    أرجع {a} + ({f} {call})']
        else:
            lines.append('    أرجع ' + ' + '.join(ps))
        s.fns.append((f, k))
        if rnd.random() < 0.4:  # default value, called with and without it
            g = s.name('ف')
            lines += [f'عرّف {g} س مع زيادة = {rnd.randrange(9)}', '    أرجع س + زيادة', f'قل ({g} 1) و ({g} 1 مع 100)']
        return lines

    def program(s):
        out = []
        for _ in range(rnd.randrange(3)):
            out += s.func()
        for t, lit in [('i', '7'), ('l', 'قائمة 3 و 1 و 2'), ('d', 'قاموس فارغ'), ('s', '"قلم"')]:
            n = s.name()
            out.append(f'ليكن {n} = {lit}')
            s.vars[t].append(n)
        out += s.block(0, 0, rnd.randrange(4, 12))
        return '\n'.join(out) + '\n'


OUT.mkdir(parents=True, exist_ok=True)
kept = tried = 0
while kept < N and tried < N * 8:
    tried += 1
    src = G().program()
    f = OUT / 'try.nahj'
    f.write_text(src, encoding='utf-8', newline='\n')
    try:
        r = subprocess.run([EXE, str(f)], capture_output=True, timeout=10, stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired:
        continue
    if r.returncode == 0 and r.stdout and len(r.stdout) < 20000:
        (OUT / f'ع{kept:04}.nahj').write_text(src, encoding='utf-8', newline='\n')
        (OUT / f'ع{kept:04}.out').write_bytes(r.stdout)
        kept += 1
(OUT / 'try.nahj').unlink()
print('kept', kept, 'of', tried)

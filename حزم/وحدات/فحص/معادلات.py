# 15 correct physics formulas + 10 dimensionally wrong ones. Expected values computed here.
import math
from _مشترك import run, unit_error, close, parse_list, Tally

g = 9.80665
R = 8.314462618

# name, program (result in variable «ن»), SI unit, expected value, SI exponents m kg s A K mol cd
RIGHT = [
 ("kinetic energy mv^2/2",
  'ليكن ك = كمية 2 مع "كغ"\nليكن ع = كمية 3 مع "م/ث"\nليكن ن = ضرب (ضرب ك في (أس ع مع 2)) في 0.5',
  "جول", 0.5*2*3**2, [2,1,-2,0,0,0,0]),
 ("potential energy mgh",
  'ليكن ن = ضرب (ضرب (كمية 5 مع "كغ") في جاذبية_الأرض) في (كمية 10 مع "م")',
  "J", 5*g*10, [2,1,-2,0,0,0,0]),
 ("Newton F=ma",
  'ليكن ن = ضرب (كمية 1.2 مع "طن") في (كمية 2.5 مع "م/ث^2")',
  "نيوتن", 1200*2.5, [1,1,-2,0,0,0,0]),
 ("momentum p=mv",
  'ليكن ن = ضرب (كمية 145 مع "غرام") في (كمية 144 مع "كم/ساعة")',
  "kg m/s", 0.145*40, [1,1,-1,0,0,0,0]),
 ("pendulum T=2pi sqrt(L/g)",
  f'ليكن ن = ضرب (جذر (قسمة (كمية 100 مع "سم") على جاذبية_الأرض)) في {2*math.pi!r}',
  "ث", 2*math.pi*math.sqrt(1.0/g), [0,0,1,0,0,0,0]),
 ("gravitation Gm1m2/r^2",
  'ليكن ك = كمية (5.972 * 10.0 ^ 24) مع "كغ"\nليكن ن = قسمة (ضرب (ضرب ثابت_الجذب في ك) في (كمية 1000 مع "كغ")) على (أس (كمية 7000 مع "كم") مع 2)',
  "N", 6.67430e-11*5.972e24*1000/7.0e6**2, [1,1,-2,0,0,0,0]),
 ("hydrostatic p=rho g h",
  'ليكن ن = ضرب (ضرب كثافة_الماء في جاذبية_الأرض) في (كمية 10 مع "م")',
  "باسكال", 1000*g*10, [-1,1,-2,0,0,0,0]),
 ("dynamic pressure rho v^2/2",
  'ليكن ن = ضرب (ضرب (كمية 1.225 مع "كغ/م^3") في (أس (كمية 30 مع "م/ث") مع 2)) في 0.5',
  "Pa", 0.5*1.225*900, [-1,1,-2,0,0,0,0]),
 ("Torricelli v=sqrt(2gh)",
  'ليكن ن = جذر (ضرب (ضرب جاذبية_الأرض في 2) في (كمية 5 مع "م"))',
  "م/ث", math.sqrt(2*g*5), [1,0,-1,0,0,0,0]),
 ("flow rate Q=Av",
  'ليكن ن = ضرب (كمية 20 مع "سم^2") في (كمية 3 مع "م/ث")',
  "m^3/s", 20e-4*3, [3,0,-1,0,0,0,0]),
 ("ideal gas p=nRT/V",
  'ليكن ن = قسمة (ضرب (ضرب (كمية 2 مع "مول") في ثابت_الغازات) في (كمية 300 مع "كلفن")) على (كمية 50 مع "لتر")',
  "Pa", 2*R*300/0.05, [-1,1,-2,0,0,0,0]),
 ("heat Q=mc dT",
  'ليكن ف = ناقص (من_مئوية 80) مع (من_مئوية 20)\nليكن ن = ضرب (ضرب (كمية 2 مع "كغ") في (كمية 4186 مع "جول/كغ/كلفن")) في ف',
  "J", 2*4186*60, [2,1,-2,0,0,0,0]),
 ("Carnot efficiency 1-Tc/Th",
  'ليكن ن = ناقص (عدد_صرف 1) مع (قسمة (كمية 300 مع "كلفن") على (كمية 500 مع "كلفن"))',
  None, 1-300/500, [0,0,0,0,0,0,0]),
 ("electric power V^2/R",
  'ليكن ن = قسمة (أس (كمية 230 مع "فولت") مع 2) على (كمية 52.9 مع "أوم")',
  "واط", 230**2/52.9, [2,1,-3,0,0,0,0]),
 ("Coulomb k q1 q2 / r^2",
  'ليكن ك = كمية 8987551792.3 مع "N m^2/C^2"\nليكن ش = ضرب (كمية 1 مع "مايكرو كولوم") في (كمية 2 مع "مايكرو كولوم")\nليكن ن = قسمة (ضرب ك في ش) على (أس (كمية 10 مع "سم") مع 2)',
  "N", 8987551792.3*1e-6*2e-6/0.1**2, [1,1,-2,0,0,0,0]),
]

PA = '(كمية 101325 مع "Pa")'
WRONG = [
 ("v = v0 + a (t missing)", 'اطبع (نص (زائد (كمية 5 مع "م/ث") مع (كمية 2 مع "م/ث^2")))'),
 ("energy = KE + momentum",
  'ليكن ك = كمية 2 مع "كغ"\nليكن ع = كمية 3 مع "م/ث"\nاطبع (نص (زائد (ضرب (ضرب ك في (أس ع مع 2)) في 0.5) مع (ضرب ك في ع)))'),
 ("s = vt + at (square missing)",
  'ليكن ز = كمية 4 مع "ث"\nاطبع (نص (زائد (ضرب (كمية 5 مع "م/ث") في ز) مع (ضرب (كمية 2 مع "م/ث^2") في ز)))'),
 ("p = p_atm + rho g (h missing)", 'اطبع (نص (زائد الضغط_الجوي مع (ضرب كثافة_الماء في جاذبية_الأرض)))'),
 ("Bernoulli p - rho v/2 (v not squared)",
  f'اطبع (نص (ناقص {PA} مع (ضرب (ضرب كثافة_الماء في (كمية 3 مع "م/ث")) في 0.5)))'),
 ("p = nT/V (R missing), asked as pressure",
  'ليكن ض = قسمة (ضرب (كمية 2 مع "مول") في (كمية 300 مع "كلفن")) على (كمية 50 مع "لتر")\nاطبع (نص (تأكد_بعد ض مع "Pa"))'),
 ("T = 2pi sqrt(g/L) (inverted)",
  'اطبع (إلى_وحدة (ضرب (جذر (قسمة جاذبية_الأرض على (كمية 1 مع "م"))) في 6.283185307179586) مع "ث")'),
 ("P = V*R instead of V^2/R", 'اطبع (إلى_وحدة (ضرب (كمية 230 مع "V") في (كمية 52.9 مع "أوم")) مع "W")'),
 ("Q = m c compared with an energy (dT missing)",
  'ليكن ح = ضرب (كمية 2 مع "كغ") في (كمية 4186 مع "J/kg/K")\nاطبع (أكبر_من ح مع (كمية 1000 مع "J"))'),
 ("gravitation Gm1m2/r (square missing)",
  'ليكن ق = قسمة (ضرب (ضرب ثابت_الجذب في (كمية 100 مع "كغ")) في (كمية 200 مع "كغ")) على (كمية 2 مع "م")\nاطبع (إلى_وحدة ق مع "N")'),
]

assert len(RIGHT) == 15 and len(WRONG) == 10
t = Tally("معادلات")
for i, (name, body, unit, exp, dims) in enumerate(RIGHT):
    value = "(صرف ن)" if unit is None else f'(إلى_وحدة ن مع "{unit}")'
    code, out, err = run(f"eq_ok_{i}", f"{body}\nاطبع {value}\nاطبع (أسس_البعد ن)")
    lines = out.strip().splitlines()
    ok = code == 0 and len(lines) == 2 and close(float(lines[0]), exp) and parse_list(lines[1]) == dims
    t.check(ok, f"[correct] {name}: expected {exp} {dims}, got {out.strip()!r} {err[:200]!r}")
for i, (name, body) in enumerate(WRONG):
    # the marker proves the program parsed and started before it was stopped
    code, out, err = run(f"eq_bad_{i}", f'اطبع "بدأ"\n{body}\nاطبع "وصل"')
    ok = unit_error(code, out, err) and "بدأ" in out and "وصل" not in out.splitlines()
    if i < 5:  # add/sub mismatches must suggest a fix
        ok = ok and ("الحل" in out or "اضربه" in out or "اقسمه" in out)
    t.check(ok, f"[wrong] {name}: code={code} out={out.strip()[:200]!r} err={err[:200]!r}")
print("correct formulas: 15, wrong formulas: 10")
t.finish()

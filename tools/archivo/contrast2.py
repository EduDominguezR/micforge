def lum(c):
    v=[x/255 for x in c]
    v=[x/12.92 if x<=0.04045 else ((x+0.055)/1.055)**2.4 for x in v]
    return 0.2126*v[0]+0.7152*v[1]+0.0722*v[2]
def ratio(a,b):
    la,lb=lum(a),lum(b); return (max(la,lb)+0.05)/(min(la,lb)+0.05)
def hx(s): return tuple(int(s[i:i+2],16) for i in (0,2,4))
def blend(fg,bg,a): return tuple(round(fg[i]*a+bg[i]*(1-a)) for i in range(3))
panel=hx("101118"); black=hx("07070c")
yellow=hx("fcee0a"); red=hx("e60012"); blue=hx("1e6bff"); cyan=hx("00f0ff")
for name,accent in [("amarillo",yellow),("Arasaka",red),("Militech",blue),("foco(cian)",cyan)]:
    rest=blend(accent,panel,0.15); hover=blend(accent,panel,0.22); pressed=blend(accent,panel,0.38)
    print(f"{name}: borde/accento vs panel {ratio(accent,panel):.2f}:1; texto accent sobre reposo {ratio(accent,rest):.2f}:1; hover {ratio(accent,hover):.2f}:1; pulsado {ratio(accent,pressed):.2f}:1; solid texto negro {ratio(hx('100917'),accent):.2f}:1")
print("fondo vs panel",f"{ratio(black,panel):.2f}:1")

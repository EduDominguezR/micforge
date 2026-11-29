def lum(c):
    vals=[]
    for v in c:
        v=v/255
        vals.append(v/12.92 if v<=0.04045 else ((v+0.055)/1.055)**2.4)
    return 0.2126*vals[0]+0.7152*vals[1]+0.0722*vals[2]
def ratio(a,b):
    la,lb=lum(a),lum(b)
    return (max(la,lb)+0.05)/(min(la,lb)+0.05)
def hx(s): return tuple(int(s[i:i+2],16) for i in (0,2,4))
pairs={
 "Aura oscuro texto/fondo":("edeff5","1a1c23"),
 "Aura claro texto/fondo":("2b2d42","f7f6f2"),
 "Cyber Night City texto/fondo":("f9f9ee","0a0a0f"),
 "Cyber Edgerunners texto/fondo":("ffeff9","1a0b2e"),
 "Gamer texto/fondo":("f4f7fe","0d0f14"),
 "CTA Aura texto/acento":("14211d","2fd28b"),
 "CTA Cyber texto/amarillo":("100917","fcee0a"),
 "CTA Gamer texto/verde":("100917","7cff4d"),
}
for k,(a,b) in pairs.items():
    print(f"{k}: {ratio(hx(a),hx(b)):.2f}:1")

import os,sys,time,random
r=sys.argv[1]; os.makedirs(r,exist_ok=True); random.seed(4)
def w(n,size=None,age=0,data=None):
    p=os.path.join(r,n); os.makedirs(os.path.dirname(p),exist_ok=True)
    open(p,'wb').write(data if data is not None else random.randbytes(size or random.randint(3000,400000)))
    t=time.time()-age*86400; os.utime(p,(t,t))
for i in range(38): w(f"IMG_{2000+i}.jpg",age=random.randint(1,900))
for i in range(12): w(f"Captura de pantalla {i+1}.png",age=random.randint(1,500))
for n in ["Factura luz marzo.pdf","Factura luz abril.pdf","manual lavadora.pdf","billetes tren.pdf","contrato.pdf"]: w(n,age=random.randint(1,700))
for n in ["notas.txt","carta.docx","presupuesto.xlsx","gastos 2026.csv","charla.pptx","cancion.mp3","vacaciones.mp4","fuentes.zip","backup-web.7z","setup_vlc.exe","node-v24.msi","pieza.stl","raro.qqq","sin extension","datos.json","<b>x".replace('<','(').replace('>',')')+".pdf","ubuntu.iso","medio.crdownload","Juego.lnk"]: w(n,age=random.randint(1,400))
d=random.randbytes(300000)
w("logo.png",data=d,age=90); w("logo (1).png",data=d,age=50); w("logo (2).png",data=d,age=2)
w("mi-proyecto/package.json",data=b"{}"); w("mi-proyecto/logo.png",data=d); w("Viejo/apuntes.pdf"); w("Viejo/foto vieja.jpg",age=1500)

import struct,zlib,math
def png(w_,h_,k):
    rows=b''
    for y in range(h_):
        rows+=b'\0'+bytes(int(c) for x in range(w_) for c in (127+127*math.sin(x/40+k),127+127*math.sin(y/30+k*2),127+127*math.cos((x+y)/50+k)))
    ch=lambda t,d: struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
    return b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>IIBBBBB',w_,h_,8,2,0,0,0))+ch(b'IDAT',zlib.compress(rows))+ch(b'IEND',b'')
for i in range(12): w(f"Captura de pantalla {i+1}.png",data=png(320,200,i),age=i*9+1)

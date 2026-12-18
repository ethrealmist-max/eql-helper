import numpy as np, math, random
from PIL import Image, ImageDraw, ImageFilter, ImageChops
random.seed(7)
N=1000  # working canvas (design space 0..1000)
def bez(p0,p1,p2,p3,n=60):
    out=[]
    for i in range(n+1):
        t=i/n; a=(1-t)**3; b=3*(1-t)**2*t; c=3*(1-t)*t*t; d=t**3
        out.append((a*p0[0]+b*p1[0]+c*p2[0]+d*p3[0], a*p0[1]+b*p1[1]+c*p2[1]+d*p3[1]))
    return out
def path(*segs):
    pts=[]
    for s in segs:
        pts+= s if not pts else s[1:]
    return pts
def mask(poly=None, ell=None, blur=0):
    m=Image.new("L",(N,N),0); d=ImageDraw.Draw(m)
    if poly: d.polygon(poly,fill=255)
    if ell: d.ellipse(ell,fill=255)
    if blur: m=m.filter(ImageFilter.GaussianBlur(blur))
    return m
canvas=Image.new("RGBA",(N,N),(0,0,0,0))
def paint(color, m, alpha=1.0):
    global canvas
    a=np.asarray(m,dtype=np.float32)/255*alpha
    layer=Image.new("RGBA",(N,N),color+(0,))
    layer.putalpha(Image.fromarray((a*255).clip(0,255).astype(np.uint8)))
    canvas=Image.alpha_composite(canvas,layer)
def grad_fill(m, c_top, c_bot, y0, y1, alpha=1.0, x_mode=False):
    global canvas
    yy=np.linspace(0,1,N)[:,None] if not x_mode else np.linspace(0,1,N)[None,:]
    t=np.clip((np.arange(N)[:,None] if not x_mode else np.arange(N)[None,:]-0)/1.0,0,None)
    idx=np.arange(N,dtype=np.float32)
    tt=np.clip((idx-y0)/(y1-y0),0,1)
    tt=tt[:,None] if not x_mode else tt[None,:]
    rgb=np.zeros((N,N,3),np.float32)
    for k in range(3): rgb[...,k]=c_top[k]*(1-tt)+c_bot[k]*tt
    a=np.asarray(m,dtype=np.float32)/255*alpha
    img=np.dstack([rgb,a*255]).clip(0,255).astype(np.uint8)
    canvas=Image.alpha_composite(canvas,Image.fromarray(img,"RGBA"))
def clip(m, region):  # intersect two masks
    return ImageChops.multiply(m,region)

# ---------- design ----------
cx=500
face=path(bez((338,330),(330,480),(400,640),(500,668)), bez((500,668),(600,640),(670,480),(662,330)), bez((662,330),(650,170),(350,170),(338,330)))
face_m=mask(face)
neck=[(430,580),(570,580),(590,760),(500,800),(410,760)]
shoulders=path(bez((60,1000),(90,820),(260,760),(420,740)), [(420,740),(500,790),(580,740)], bez((580,740),(740,760),(910,820),(940,1000)))
hair_back=path(bez((500,95),(230,100),(170,420),(160,1000)), [(160,1000),(840,1000)], bez((840,1000),(830,420),(770,100),(500,95)))

# hair behind
grad_fill(mask(hair_back), (214,214,232), (150,150,180), 100, 1000)
for i in range(140):  # strands
    x0=random.uniform(200,800); side=-1 if x0<500 else 1
    xs=x0+side*random.uniform(0,40)
    pts=bez((500+(x0-500)*0.4,110),(x0-side*30,300),(xs+side*20,650),(xs+side*random.uniform(10,60),1000),40)
    m=Image.new("L",(N,N),0); ImageDraw.Draw(m).line(pts,fill=255,width=random.choice([2,3,4]))
    m=clip(m,mask(hair_back))
    c=random.choice([(240,240,252),(180,180,205),(255,255,255),(160,160,190)])
    paint(c,m.filter(ImageFilter.GaussianBlur(0.8)),random.uniform(0.25,0.6))

# shoulders / cloak
sh_m=mask(shoulders)
grad_fill(sh_m,(78,44,112),(34,18,52),740,1000)
for fx in [300,380,620,700]:  # folds
    fm=Image.new("L",(N,N),0); ImageDraw.Draw(fm).line(bez((fx,770),(fx-20,850),(fx+10,920),(fx-10,1000),30),fill=255,width=18)
    paint((20,8,32),clip(fm.filter(ImageFilter.GaussianBlur(12)),sh_m),0.55)
    paint((120,80,160),clip(fm.filter(ImageFilter.GaussianBlur(8)).transform((N,N),Image.AFFINE,(1,0,-14,0,1,0)),sh_m),0.25)
# collar trim
trim=Image.new("L",(N,N),0); ImageDraw.Draw(trim).line([(400,742),(500,800),(600,742)],fill=255,width=16)
paint((206,168,90),trim.filter(ImageFilter.GaussianBlur(1)),0.95)

# neck
nm=mask(neck)
grad_fill(nm,(70,60,96),(92,80,122),580,780)
paint((40,32,60),clip(mask(ell=(380,560,620,700),blur=30),nm),0.7)  # shadow under jaw

# ears
for s in (-1,1):
    ear=path(bez((500+s*155,385),(500+s*215,350),(500+s*285,300),(500+s*318,282)), bez((500+s*318,282),(500+s*270,360),(500+s*220,440),(500+s*160,480)))
    em=mask(ear)
    grad_fill(em,(112,98,142),(76,64,104),282,480)
    inner=path(bez((500+s*170,400),(500+s*215,370),(500+s*260,330),(500+s*290,305)), bez((500+s*290,305),(500+s*250,370),(500+s*210,430),(500+s*172,455)))
    paint((58,46,80),mask(inner,blur=6),0.6)

# face base: gradient lit from upper left
grad_fill(face_m,(122,108,154),(88,76,118),200,670)
# form shading
paint((52,42,76),clip(mask(ell=(560,240,760,700),blur=60),face_m),0.55)      # right side in shade
paint((52,42,76),clip(mask(ell=(300,240,420,700),blur=50),face_m),0.25)
paint((60,48,84),clip(mask([(390,470),(450,540),(500,560),(430,600),(370,520)],blur=25),face_m),0.45)  # under left cheekbone
paint((60,48,84),clip(mask([(610,470),(550,540),(500,560),(570,600),(630,520)],blur=25),face_m),0.55)
for s in (-1,1):  # eye sockets
    paint((50,40,74),clip(mask(ell=(500+s*80-75,345,500+s*80+75,445),blur=22),face_m),0.55)
paint((150,136,184),clip(mask(ell=(420,215,580,320),blur=40),face_m),0.45)   # forehead light
paint((150,136,184),mask([(488,400),(512,400),(516,520),(484,520)],blur=10),0.45)  # nose bridge light
paint((150,136,184),clip(mask(ell=(375,440,470,500),blur=25),face_m),0.35)  # cheekbone light
paint((140,126,176),clip(mask(ell=(465,610,535,655),blur=18),face_m),0.35)  # chin light
# nose
paint((48,38,70),mask([(518,410),(540,510),(528,535),(510,525)],blur=10),0.6)
paint((40,30,60),mask(ell=(470,515,492,530),blur=4),0.6); paint((40,30,60),mask(ell=(510,515,532,530),blur=4),0.6)
# lips
upper=path(bez((442,580),(470,566),(490,570),(500,575)), bez((500,575),(510,570),(530,566),(558,580)), bez((558,580),(530,586),(470,586),(442,580)))
lower=path(bez((448,582),(470,612),(530,612),(552,582)), [(552,582),(448,582)])
grad_fill(mask(upper,blur=1.5),(118,72,118),(104,60,104),566,586)
grad_fill(mask(lower,blur=1.5),(140,90,140),(112,66,112),582,612)
paint((175,135,180),mask(ell=(482,590,518,602),blur=5),0.5)
paint((40,24,46),mask([(445,580),(500,585),(555,580),(500,588)],blur=2),0.7)

# eyes
for s in (-1,1):
    ex=500+s*82; ey=400
    eye=path(bez((ex-40*s,ey+5),(ex-16*s,ey-20),(ex+22*s,ey-19),(ex+43*s,ey-3)), bez((ex+43*s,ey-3),(ex+22*s,ey+13),(ex-14*s,ey+16),(ex-40*s,ey+5)))
    em=mask(eye,blur=1)
    paint((196,186,212),em,1.0)
    # glow
    paint((170,90,255),mask(ell=(ex-60,ey-45,ex+60,ey+45),blur=25),0.35)
    # iris & pupil
    paint((140,60,220),clip(mask(ell=(ex-17,ey-19,ex+17,ey+15),blur=1),em),1.0)
    paint((200,140,255),clip(mask(ell=(ex-9,ey-12,ex+9,ey+6),blur=3),em),0.8)
    paint((30,10,50),clip(mask(ell=(ex-6,ey-8,ex+6,ey+4),blur=1),em),0.9)
    paint((255,255,255),mask(ell=(ex-8,ey-14,ex-1,ey-7),blur=1),0.9)
    # upper lid / lashes
    lid=Image.new("L",(N,N),0); ImageDraw.Draw(lid).line(bez((ex-42*s,ey+5),(ex-16*s,ey-22),(ex+22*s,ey-21),(ex+47*s,ey-6),30),fill=255,width=6)
    paint((20,12,30),lid.filter(ImageFilter.GaussianBlur(1)),0.95)
    # brow: white, sharp, angled up at the outside
    brow=path(bez((ex-44*s,ey-46),(ex-10*s,ey-54),(ex+28*s,ey-60),(ex+60*s,ey-76)), bez((ex+60*s,ey-76),(ex+28*s,ey-55),(ex-10*s,ey-47),(ex-44*s,ey-41)))
    paint((236,236,248),mask(brow,blur=1.2),0.85)

# front hair: centre parting, sweeping to the sides over the temples
front=path(bez((500,120),(380,120),(320,210),(318,330)), bez((318,330),(330,280),(420,190),(500,175)), bez((500,175),(580,190),(670,280),(682,330)), bez((682,330),(680,210),(620,120),(500,120)))
grad_fill(mask(front,blur=1),(246,246,255),(196,196,220),120,330)
side_l=path(bez((330,300),(300,450),(300,620),(320,1000)), [(320,1000),(230,1000)], bez((230,1000),(220,700),(240,420),(330,300)))
side_r=[(1000-x,y) for x,y in side_l]
for sm in (side_l,side_r):
    grad_fill(mask(sm,blur=1),(236,236,250),(170,170,200),300,1000)
for i in range(110):
    s=random.choice((-1,1))
    x0=500+s*random.uniform(5,40)
    pts=bez((x0,125),(500+s*random.uniform(80,150),140),(500+s*random.uniform(160,200),250),(500+s*random.uniform(175,190),330),30)
    if random.random()<0.6:
        pts+=bez(pts[-1],(500+s*random.uniform(195,215),500),(500+s*random.uniform(190,215),760),(500+s*random.uniform(200,260),1000),40)[1:]
    m=Image.new("L",(N,N),0); ImageDraw.Draw(m).line(pts,fill=255,width=random.choice([2,2,3]))
    c=random.choice([(255,255,255),(200,200,224),(170,170,200),(250,250,255)])
    paint(c,m.filter(ImageFilter.GaussianBlur(0.7)),random.uniform(0.3,0.7))
# sheen on the hair
paint((255,255,255),mask(ell=(370,140,450,200),blur=16),0.35)

# circlet
cm=Image.new("L",(N,N),0); ImageDraw.Draw(cm).line(bez((330,290),(400,215),(600,215),(670,290),40),fill=255,width=12)
paint((200,204,222),cm.filter(ImageFilter.GaussianBlur(1)),1.0)
cm2=Image.new("L",(N,N),0); ImageDraw.Draw(cm2).line(bez((330,286),(400,211),(600,211),(670,286),40),fill=255,width=4)
paint((255,255,255),cm2.filter(ImageFilter.GaussianBlur(1)),0.8)
gem=[(500,192),(522,222),(500,252),(478,222)]
paint((170,90,250),mask(ell=(450,170,550,275),blur=20),0.5)
grad_fill(mask(gem,blur=1),(220,170,255),(110,40,190),192,252)
paint((255,255,255),mask(ell=(490,204,500,214),blur=2),0.9)
# clasp
paint((214,176,96),mask(ell=(470,778,530,838),blur=1),1.0)
paint((150,70,230),mask(ell=(484,792,516,824),blur=1),1.0)
paint((255,240,200),mask(ell=(489,797,499,807),blur=2),0.8)

canvas.save("full.png")
print("ok")

import os,glob,time
from multiprocessing import Pool
from PIL import Image
D='../'
def go(f):
    o=D+'frames/'+os.path.basename(f)[:-4]+'.webp'
    if os.path.exists(o) and os.path.getmtime(o)>os.path.getmtime(f): return
    if time.time()-os.path.getmtime(f)<2: return
    Image.open(f).save(o,quality=80,alpha_quality=85,method=4)
if __name__=='__main__':
    os.makedirs(D+'img',exist_ok=True); m=Image.open('f/sprig.png'); m=m.crop(m.getbbox()); m.thumbnail((480,480)); m.save(D+'img/sprig.webp',quality=88)
    with Pool(2) as p: p.map(go,sorted(glob.glob('f/[ab]*.png')))
    fs=glob.glob(D+'frames/*'); print(len(fs),sum(map(os.path.getsize,fs))/1e6,'MB')

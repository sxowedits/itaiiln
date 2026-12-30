import sys, os; os.makedirs('f',exist_ok=True); exec(open('scene.py').read())
p=sys.argv[1]
if p=='sprig': sprig(); render('f/sprig.png',1440,48); sys.exit()
n=154 if p=='a' else 106; sc.render.threads_mode='FIXED'; sc.render.threads=2
if p=='b': setup2()
for i in sorted(range(n),key=lambda i:(i%8!=0,i%2,i)):
    if os.path.exists(f'f/{p}{i:03d}.png'): continue
    (clip1 if p=='a' else clip2)(i/25); render(f'f/{p}{i:03d}.png',1440,10)

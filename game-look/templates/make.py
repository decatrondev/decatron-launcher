#!/usr/bin/env python3
"""Genera las tres plantillas de partida (Cine, Aventura y Terror): el diseño en design.json y las capas del paisaje en PNG.
Uso: python3 make.py [carpeta de salida]. Necesita Pillow. El logo (logo.png) y las letras (fonts/) los pone quien las usa."""
import json, math, sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

T = {
 'cine': dict(sky=['#070b24', '#2c3f9e', '#7d8cf0'], hill=['#1d2a6b', '#111a47', '#060a20'], c='#4d7dff', on='#ffffff', font='Anton', r=6, part='dust', moon='#dfe6ff', st='fill', dk='#0d1224'),
 'aventura': dict(sky=['#2877b8', '#8fd0ee', '#ffe3a8'], hill=['#5b9b62', '#35703f', '#1a3f25'], c='#f2b632', on='#2b1a00', font='Press Start 2P', r=0, part='snow', moon='#fff6c9', st='block', dk='#14261c'),
 'terror': dict(sky=['#050304', '#2a0709', '#7c1514'], hill=['#2b0a0b', '#170506', '#060203'], c='#c81e1e', on='#ffffff', font='Permanent Marker', r=0, part='embers', moon='#e5532f', st='line', dk='#140506'),
}
W, H, SIDE = 1920, 1080, 64   # SIDE: lo que sobra a cada lado para que al moverse no se vea el borde


def rgb(c): return tuple(int(c[i:i + 2], 16) for i in (1, 3, 5))


def scene(k, out):
    t, s = T[k], 7

    def r():
        nonlocal s
        s = s * 16807 % 2147483647
        return s / 2147483647

    stops = [rgb(c) for c in t['sky']]
    sky = Image.new('RGBA', (W, H))
    d = ImageDraw.Draw(sky)
    for y in range(H):
        p = min(y / 1000, 1) * 2
        a, b, f = stops[min(int(p), 1)], stops[min(int(p), 1) + 1], p - min(int(p), 1)
        d.line([(0, y), (W, y)], fill=tuple(round(a[i] + (b[i] - a[i]) * f) for i in range(3)) + (255,))
    if k != 'aventura':
        stars = Image.new('RGBA', (W, H))
        sd = ImageDraw.Draw(stars)
        for _ in range(130):
            q = 6 if r() < .15 else 3
            x, y = int(r() * W), int(r() * 560)
            sd.rectangle([x, y, x + q - 1, y + q - 1], fill=(255, 255, 255, 176))
        sky.alpha_composite(stars)
    glow = Image.new('L', (W, H))
    ImageDraw.Draw(glow).rectangle([1330, 130, 1499, 299], fill=255)
    halo = Image.new('RGBA', (W, H), rgb(t['moon']) + (0,))
    halo.putalpha(glow.filter(ImageFilter.GaussianBlur(60)))
    sky.alpha_composite(halo)
    ImageDraw.Draw(sky).rectangle([1330, 130, 1499, 299], fill=rgb(t['moon']) + (255,))
    sky.convert('RGB').save(out / 'bg0.png', optimize=True)
    layers = [dict(src='bg0.png')]
    for i, (base, amp, b) in enumerate([(640, 210, 48), (790, 150, 40), (930, 90, 32)]):
        im = Image.new('RGBA', (W + 2 * SIDE, H))
        d, h, color = ImageDraw.Draw(im), base, rgb(t['hill'][i]) + (255,)

        def box(x, y, w, hh, c=color): d.rectangle([round(x) + SIDE, round(y), round(x + w) + SIDE - 1, round(y + hh) - 1], fill=c)
        edge = tuple(round(v + (255 - v) * .08) for v in color[:3]) + (255,)
        for x in range(-SIDE, W + SIDE + b, b):
            h = max(base - amp, min(base + amp * .5, h + (r() - .5) * b * 2.4))
            y = math.floor(h / b + .5) * b
            box(x, y, b + 1, H)
            box(x, y, b + 1, b / 3, edge)
            if r() < .13 and i < 2:
                box(x + b / 3, y - b * 3, b / 3, b * 3)
                box(x - b / 2, y - b * 4.5, b * 2, b * 2.2)
            if i == 1 and r() < .07:
                box(x - b, y - b * 3, b * 3, b * 3)
                light = rgb('#ff5a2a' if k == 'terror' else '#ffd479') + (255,)
                box(x - b * .5, y - b * 2, b * .6, b * .6, light)
                box(x + b * .9, y - b * 2, b * .6, b * .6, light)
        top = im.getbbox()[1]   # solo se guarda lo que tiene dibujo: menos memoria
        im.crop((0, top, im.width, H)).save(out / f'bg{i + 1}.png', optimize=True)
        layers.append(dict(src=f'bg{i + 1}.png', x=-SIDE, y=top, w=im.width, h=H - top, depth=(i + 1) * 17))
    return layers


def es(s, en): return s if s == en else {'es': s, 'en': en}


def design(k, layers):
    t, mid = T[k], k == 'aventura'
    white, al = '#ffffff', 'center' if mid else 'left'

    def el(type, x, y, w, h, **o): return dict(type=type, x=x, y=y, w=w, h=h, **{'anim': 'fade', **o})
    def logo(x, y, w, h): return el('image', x, y, w, h, src='logo.png')
    def button(text, act, x, y, w, h, **o):
        return el('button', x, y, w, h, **{**dict(act=act, text=text, fill=t['dk'], line=t['c'], color=white, style=t['st'], size=24 if mid else 36,
                  font=t['font'] if mid else 'Inter', radius=t['r'], align=al, anim='fade' if mid else 'slide'), **o})
    def main(text, act, x, y, w, h, **o): return button(text, act, x, y, w, h, **{**dict(fill=t['c'], color=t['on'], size=34 if mid else 54, font=t['font']), **o})
    def title(text, x, y, w, h, s, **o): return el('text', x, y, w, h, **{**dict(text=text, font=t['font'], size=s), **o})
    def text(x, y, w, h, s, **o): return el('text', x, y, w, h, size=s, **o)
    def panel(x, y, w, h, *items): return el('panel', x, y, w, h, fill=t['dk'], radius=t['r'], items=list(items))
    def social(x, y, w, h): return el('social', x, y, w, h, fill=t['dk'], radius=t['r'], items=[
        dict(text=n, url=u) for n, u in (('Twitch', 'https://www.twitch.tv/'), ('Discord', 'https://discord.com/'), ('YouTube', 'https://www.youtube.com/'))])
    x, w, ce = (660, 600, dict(align='center')) if mid else (130, 520, dict(align='center'))
    dim = '#d5dbea'
    options, leave = es('Opciones', 'Options'), es('Salir', 'Quit')
    return dict(v=1, background=dict(color=t['sky'][1], layers=layers), screens=dict(
        loading=dict(background=dict(shade=45), parts=[
            logo(820, 120, 280, 370), title('{NAME}', 360, 510, 1200, 150, 120, **ce),
            text(360, 690, 1200, 60, 36, text=es('Consejo: lee las reglas de la serie antes de construir.', 'Tip: read the series rules before you build.'), **ce),
            dict(type='bar', x=460, y=800, w=1000, h=26, fill=t['c']), dict(type='mojang', x=700, y=880, w=520, h=130)]),
        connecting=dict(background=dict(shade=35, move='zoom', particles=t['part']), parts=[
            logo(820, 190, 280, 370), title(es('Entrando a {name}', 'Joining {name}'), 360, 600, 1200, 110, 72, **ce),
            text(360, 730, 1200, 60, 38, bind='status', **ce), button(es('Cancelar', 'Cancel'), 'cancel', 760, 900, 400, 80, align='center')]),
        menu=dict(background=dict(shade=5 if mid else 20, move='parallax', particles=t['part']), parts=[
            logo(840, 50, 240, 300) if mid else logo(1090, 90, 490, 650),
            title('{NAME}', 560 if mid else 125, 345 if mid else 120, 800 if mid else 900, 110 if mid else 190, 90 if mid else 190, align=al),
            text(560 if mid else 135, 455 if mid else 305, 800 if mid else 700, 56, 34 if mid else 36, text=es('Servidor encendido. 24 jugando', 'Server online. 24 playing'), align=al),
            main(es('Jugar', 'Play'), 'play', x, 540 if mid else 420, w, 100 if mid else 124),
            button(es('Un jugador', 'Singleplayer'), 'singleplayer', x, 660 if mid else 568, w, 76),
            button(es('Multijugador', 'Multiplayer'), 'multiplayer', x, 748 if mid else 656, w, 76),
            button(options, 'options', x, 836 if mid else 744, 292 if mid else 252, 76),
            button(leave, 'quit', x + (308 if mid else 268), 836 if mid else 744, 292 if mid else 252, 76),
            panel(1370, 600 if mid else 770, 430, 210, dict(text=es('Hoy', 'Today'), size=24), dict(text=es('Empieza el episodio 3', 'Episode 3 starts'), size=34, bold=True),
                  dict(text=es('Nos vemos a las 20:00 en el pueblo.', 'See you at 8 PM in the village.'), size=26, color=dim)),
            social(660 if mid else 130, 935 if mid else 880, 600 if mid else 520, 68),
            el('text', 24, 1020, 1000, 44, bind='version', size=26, anim='none')]),
        pause=dict(background=dict(shade=60 if mid else 50), parts=[
            logo(130, 90, 150, 190), title(es('Pausa', 'Paused'), 310, 120, 700, 120, 90),
            main(es('Seguir jugando', 'Keep playing'), 'resume', 130, 330, 560, 110, size=28 if mid else 44),
            button(es('Progresos', 'Advancements'), 'advancements', 130, 466, 272, 76, size=20 if mid else 36), button(es('Estadísticas', 'Statistics'), 'stats', 418, 466, 272, 76, size=20 if mid else 36),
            button(options, 'options', 130, 556, 560, 76), button(es('Desconectarse', 'Disconnect'), 'disconnect', 130, 646, 560, 76),
            panel(1180, 330, 580, 392, dict(text=es('Reglas', 'Rules'), size=34, bold=True), *[dict(text=es(a, b), size=26, color=dim) for a, b in (
                ('No rompas lo que no es tuyo.', "Don't break what isn't yours."), ('Sin trampas ni mods de ventaja.', 'No cheats or unfair mods.'), ('Avisa antes de un combate.', 'Give notice before a fight.'))]),
            social(130, 780, 560, 68)]),
        disconnected=dict(background=dict(shade=55, move='zoom', particles=t['part']), parts=[
            logo(840, 110, 240, 310), title(es('Fuera de la serie', 'Out of the series'), 360, 440, 1200, 120, 50 if mid else 80, **ce),
            text(360, 570, 1200, 140, 38, bind='reason', **ce),
            main(es('Volver a entrar', 'Join again'), 'reconnect', 660, 740, 600, 110, align='center', size=30 if mid else 46),
            button(es('Ir al menú', 'Go to menu'), 'back', 660, 872, 600, 80, align='center')])))


if __name__ == '__main__':
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent
    for k in T:
        out = root / k
        out.mkdir(parents=True, exist_ok=True)
        (out / 'design.json').write_text(json.dumps(design(k, scene(k, out)), ensure_ascii=False, indent=1) + '\n', encoding='utf-8')
        print(k, sum(f.stat().st_size for f in out.iterdir()) // 1024, 'KB')

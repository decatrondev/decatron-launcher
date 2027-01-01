package net.decatron.look;

import com.mojang.blaze3d.platform.NativeImage;
import com.mojang.blaze3d.platform.TextureUtil;

/** Una imagen en la tarjeta gráfica. Los colores de los puntos son siempre ARGB; en estas versiones el juego los guarda al revés. */
final class Texture {
    final int id;

    Texture(NativeImage i) {
        id = TextureUtil.generateTextureId();
        TextureUtil.prepareImage(id, i.getWidth(), i.getHeight());
        i.upload(0, 0, 0, 0, 0, i.getWidth(), i.getHeight(), true, true, false, false);
    }

    void close() { TextureUtil.releaseTextureId(id); }

    private static int swap(int c) { return c & 0xFF00FF00 | (c & 255) << 16 | c >> 16 & 255; }
    static int get(NativeImage i, int x, int y) { return swap(i.getPixelRGBA(x, y)); }
    static void set(NativeImage i, int x, int y, int argb) { i.setPixelRGBA(x, y, swap(argb)); }
}

package net.decatron.look;

import com.mojang.blaze3d.platform.NativeImage;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import net.minecraft.client.gui.Font;

/** El aspecto sencillo: fondo, logo y nombre de la serie. Todo lo demás de la pantalla es del juego. */
public final class Draw {
    private static boolean ready;
    private static Texture logo, background;
    private static float brightness;

    private Draw() {}

    private static void textures(Look l) {
        if (ready) return;
        ready = true;
        logo = load(l.logo, false);
        background = load(l.background, true);
    }

    /** Una imagen dañada es como si no estuviera. */
    private static Texture load(Look.Image image, boolean measure) {
        if (image == null) return null;
        try (InputStream in = Files.newInputStream(image.file()); NativeImage i = NativeImage.read(in)) {
            if (measure) brightness = brightness(i);
            return new Texture(i);
        } catch (IOException | RuntimeException e) {
            return null;
        }
    }

    private static float brightness(NativeImage i) {
        float sum = 0;
        for (int y = 0; y < 24; y++) for (int x = 0; x < 24; x++) {
            int c = Texture.get(i, (x * 2 + 1) * i.getWidth() / 48, (y * 2 + 1) * i.getHeight() / 48);
            sum += (.3f * (c >> 16 & 255) + .59f * (c >> 8 & 255) + .11f * (c & 255)) / 255;
        }
        return sum / 576;
    }

    private static void quad(Canvas g, Texture t, int x, int y, int w, int h, float u0, float v0, float u1, float v1, int color) {
        g.quads(t == null ? Canvas.Kind.SOLID : Canvas.Kind.PICTURE, t, new float[] {x, y, x + w, y + h, u0, v0, u1, v1}, new int[] {color}, 1, x, y, w, h);
    }

    /** El fondo de la serie en lugar del paisaje del menú. Falso si no tiene.
     *  {@code mainMenu}: ahí el juego no pone su propia sombra y hay más letras. */
    public static boolean background(Canvas g, int width, int height, boolean mainMenu) {
        Look l = Look.get();
        if (l == null) return false;
        textures(l);
        if (background == null) return false;
        float[] c = Look.cover(l.background, width, height);
        quad(g, background, 0, 0, width, height, c[0], c[2], c[1], c[3], -1);
        quad(g, null, 0, 0, width, height, 0, 0, 0, 0, Math.round(Look.shade(brightness, mainMenu) * 255) << 24);
        return true;
    }

    private static void logo(Canvas g, Look l, int centerX, int centerY, int side) {
        textures(l);
        if (logo == null || side < 8) return;
        int[] s = Look.fit(l.logo, side);
        quad(g, logo, centerX - s[0] / 2, centerY - s[1] / 2, s[0], s[1], 0, 0, 1, 1, -1);
    }

    private static void text(Canvas g, Font font, String s, int x, int y) { g.text(1, font, net.minecraft.network.chat.Component.literal(s).getVisualOrderText(), x, y, -1); }

    /** Logo grande y nombre, encima de un texto del juego que empieza en {@code bottom}. */
    public static void header(Canvas g, Font font, int width, int bottom) {
        Look l = Look.get();
        if (l == null || Stage.has(Design.Scene.CONNECTING)) return;
        int nameY = bottom - 22, side = Math.min(72, nameY - 12);
        logo(g, l, width / 2, nameY - 6 - side / 2, side);
        text(g, font, l.name, width / 2 - font.width(l.name) / 2, nameY);
    }

    /** Logo pequeño y nombre en una línea. Con {@code centerX} negativo, pegado a la izquierda. */
    public static void line(Canvas g, Font font, int centerX, int centerY, int side, int maxWidth) {
        Look l = Look.get();
        if (l == null) return;
        textures(l);
        String name = l.name;
        int gap = logo == null ? 0 : side + 6;
        if (font.width(name) > maxWidth - gap) name = font.plainSubstrByWidth(name, maxWidth - gap - font.width("…")) + "…";
        int x = centerX < 0 ? 8 : centerX - (gap + font.width(name)) / 2;
        logo(g, l, x + side / 2, centerY, side);
        text(g, font, name, x + gap, centerY - 4);
    }
}

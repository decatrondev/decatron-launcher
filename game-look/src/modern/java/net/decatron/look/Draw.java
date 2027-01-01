package net.decatron.look;

import com.mojang.blaze3d.platform.NativeImage;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.renderer.texture.TextureContents;
import net.minecraft.client.renderer.texture.TextureProvider2d;
import net.minecraft.client.resources.metadata.texture.TextureMetadataSection;
import net.minecraft.client.renderer.texture.MipmapStrategy;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.resources.ResourceManager;

/** Dibuja lo de la serie. Todo lo demás de la pantalla es del juego. */
public final class Draw {
    private static final Identifier LOGO = Identifier.fromNamespaceAndPath("decatron-look", "logo");
    private static final Identifier BACKGROUND = Identifier.fromNamespaceAndPath("decatron-look", "background");
    private static boolean ready, hasLogo, hasBackground;
    private static float brightness;

    private Draw() {}

    private static final class FromDisk extends TextureProvider2d {
        private final Look.Image image;
        FromDisk(Look.Image image) { this.image = image; }
        @Override public TextureContents prepareState(ResourceManager resources, Identifier id) throws IOException {
            try (InputStream in = Files.newInputStream(image.file())) {
                return new TextureContents(NativeImage.read(in), new TextureMetadataSection(true, true, MipmapStrategy.AUTO, 0));
            }
        }
    }

    private static void textures(Look l) {
        if (ready) return;
        ready = true;
        hasLogo = register(LOGO, l.logo);
        hasBackground = register(BACKGROUND, l.background);
    }

    /** Una imagen dañada es como si no estuviera. */
    private static boolean register(Identifier id, Look.Image image) {
        if (image == null) return false;
        try (InputStream in = Files.newInputStream(image.file()); NativeImage ok = NativeImage.read(in)) {
            Minecraft.getInstance().getTextureManager().registerProvider(id, new FromDisk(image));
            if (id == BACKGROUND) brightness = brightness(ok);
            return true;
        } catch (IOException | RuntimeException e) {
            return false;
        }
    }

    private static float brightness(NativeImage i) {
        float sum = 0;
        for (int y = 0; y < 24; y++) for (int x = 0; x < 24; x++) {
            int c = i.getPixel((x * 2 + 1) * i.getWidth() / 48, (y * 2 + 1) * i.getHeight() / 48);
            sum += (.3f * (c >> 16 & 255) + .59f * (c >> 8 & 255) + .11f * (c & 255)) / 255;
        }
        return sum / 576;
    }

    /** El fondo de la serie en lugar del paisaje del menú. Falso si no tiene.
     *  {@code mainMenu}: ahí el juego no pone su propia sombra y hay más letras. */
    public static boolean background(GuiGraphicsExtractor g, int width, int height, boolean mainMenu) {
        Look l = Look.get();
        if (l == null) return false;
        textures(l);
        if (!hasBackground) return false;
        float[] c = Look.cover(l.background, width, height);
        g.blit(BACKGROUND, 0, 0, width, height, c[0], c[1], c[2], c[3]);
        g.fill(0, 0, width, height, Math.round(Look.shade(brightness, mainMenu) * 255) << 24);
        return true;
    }

    private static void logo(GuiGraphicsExtractor g, Look l, int centerX, int centerY, int side) {
        textures(l);
        if (!hasLogo || side < 8) return;
        int[] s = Look.fit(l.logo, side);
        int x = centerX - s[0] / 2, y = centerY - s[1] / 2;
        g.blit(LOGO, x, y, x + s[0], y + s[1], 0, 1, 0, 1);
    }

    /** Logo grande y nombre, encima de un texto del juego que empieza en {@code bottom}. */
    public static void header(GuiGraphicsExtractor g, Font font, int width, int bottom) {
        Look l = Look.get();
        if (l == null || Stage.has(Design.Scene.CONNECTING)) return;
        int nameY = bottom - 22, side = Math.min(72, nameY - 12);
        logo(g, l, width / 2, nameY - 6 - side / 2, side);
        g.centeredText(font, l.name, width / 2, nameY, -1);
    }

    /** Logo pequeño y nombre en una línea. Con {@code centerX} negativo, pegado a la izquierda. */
    public static void line(GuiGraphicsExtractor g, Font font, int centerX, int centerY, int side, int maxWidth) {
        Look l = Look.get();
        if (l == null) return;
        textures(l);
        String name = l.name;
        int gap = !hasLogo ? 0 : side + 6;
        if (font.width(name) > maxWidth - gap) name = font.plainSubstrByWidth(name, maxWidth - gap - font.width("…")) + "…";
        int x = centerX < 0 ? 8 : centerX - (gap + font.width(name)) / 2;
        logo(g, l, x + side / 2, centerY, side);
        g.text(font, name, x + gap, centerY - 4, -1);
    }
}

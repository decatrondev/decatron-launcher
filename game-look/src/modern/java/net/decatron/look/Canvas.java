package net.decatron.look;

import net.decatron.look.mixin.GraphicsAccessor;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.GuiPipeline;
import net.minecraft.client.gui.navigation.ScreenRectangle;
import net.minecraft.client.gui.render.TextureSetup;
import net.minecraft.client.gui.screens.LoadingOverlay;
import net.minecraft.util.FormattedCharSequence;
import org.joml.Matrix3x2f;

/** Dónde se dibuja. Cada familia de versiones de Minecraft tiene la suya; {@link Stage} no sabe cuál es. */
public final class Canvas {
    /** Color solo, imagen, o imagen que tapa toda la pantalla sin nada transparente. */
    enum Kind { SOLID, PICTURE, WHOLE }

    private final GuiGraphicsExtractor g;

    public Canvas(GuiGraphicsExtractor g) { this.g = g; }

    /** Negativo si el ratón no cuenta. */
    int mouseX() { return g.mouseX(); }

    /** Lo que sigue va encima de lo ya dibujado. */
    void above() { g.nextStratum(); }

    /** Cada rectángulo: x0, y0, x1, y1, u0, v0, u1, v1 y su color. */
    void quads(Kind kind, Texture texture, float[] at, int[] colors, int n, int x, int y, int width, int height) {
        GuiPipeline p = kind == Kind.SOLID ? GuiPipeline.DEFAULT : kind == Kind.WHOLE ? GuiPipeline.OPAQUE_TEXTURED_BACKGROUND : GuiPipeline.TEXTURED;
        ((GraphicsAccessor) g).decatronLook$state().addGuiElement(new Quads(p, texture == null ? TextureSetup.noTexture() : texture.setup, new Matrix3x2f(g.pose()), at, colors, n, new ScreenRectangle(x, y, width, height)));
    }

    void text(float scale, Font font, FormattedCharSequence s, int x, int y, int color) {
        g.pose().pushMatrix();
        g.pose().scale(scale, scale);
        g.text(font, s, x, y, color);
        g.pose().popMatrix();
    }

    void mojang(float scale, int x, int y, int half, int height, int color) {
        g.pose().pushMatrix();
        g.pose().scale(scale, scale);
        g.blit(GuiPipeline.MOJANG_LOGO, LoadingOverlay.MOJANG_STUDIOS_LOGO_LOCATION, x - half, y, -.0625f, 0, half, height, 120, 60, 120, 120, color);
        g.blit(GuiPipeline.MOJANG_LOGO, LoadingOverlay.MOJANG_STUDIOS_LOGO_LOCATION, x, y, .0625f, 60, half, height, 120, 60, 120, 120, color);
        g.pose().popMatrix();
    }
}

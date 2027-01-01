package net.decatron.look;

import com.mojang.blaze3d.systems.RenderSystem;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.resources.ResourceLocation;
import net.minecraft.util.FormattedCharSequence;

/** Dónde se dibuja, en las versiones donde todo sale a la pantalla al momento. {@link Stage} no sabe cuál es. */
public final class Canvas {
    /** Color solo, imagen, o imagen que tapa toda la pantalla sin nada transparente. */
    enum Kind { SOLID, PICTURE, WHOLE }

    private static final ResourceLocation MOJANG = ResourceLocation.tryParse("textures/gui/title/mojangstudios.png");
    private final GuiGraphics g;

    public Canvas(GuiGraphics g) { this.g = g; }

    int mouseX() {
        Minecraft mc = Minecraft.getInstance();
        return (int) (mc.mouseHandler.xpos() * mc.getWindow().getGuiScaledWidth() / Math.max(1, mc.getWindow().getScreenWidth()));
    }

    void above() {}

    /** Cada rectángulo: x0, y0, x1, y1, u0, v0, u1, v1 y su color. */
    void quads(Kind kind, Texture texture, float[] at, int[] colors, int n, int x, int y, int width, int height) {
        g.flush();   // lo que el juego tenga a medio enviar va debajo
        RenderSystem.disableDepthTest();
        if (kind == Kind.WHOLE) RenderSystem.disableBlend(); else { RenderSystem.enableBlend(); RenderSystem.defaultBlendFunc(); }
        RenderSystem.setShaderColor(1, 1, 1, 1);
        if (texture == null) RenderSystem.setShader(GameRenderer::getPositionColorShader);
        else { RenderSystem.setShader(GameRenderer::getPositionTexColorShader); RenderSystem.setShaderTexture(0, texture.id); }
        Old.draw(g.pose().last().pose(), texture != null, at, colors, n);
        RenderSystem.disableBlend();
        RenderSystem.enableDepthTest();
    }

    void text(float scale, Font font, FormattedCharSequence s, int x, int y, int color) {
        RenderSystem.disableDepthTest();
        g.pose().pushPose();
        g.pose().scale(scale, scale, 1);
        g.drawString(font, s, x, y, color);
        g.pose().popPose();
        g.flush();
        RenderSystem.enableDepthTest();
    }

    /** Igual que lo dibuja la carga del juego. */
    void mojang(float scale, int x, int y, int half, int height, int color) {
        g.flush();
        g.pose().pushPose();
        g.pose().scale(scale, scale, 1);
        RenderSystem.disableDepthTest();
        RenderSystem.enableBlend();
        RenderSystem.blendFunc(770, 1);
        g.setColor(1, 1, 1, (color >>> 24) / 255f);
        g.blit(MOJANG, x - half, y, half, height, -.0625f, 0, 120, 60, 120, 120);
        g.blit(MOJANG, x, y, half, height, .0625f, 60, 120, 60, 120, 120);
        g.setColor(1, 1, 1, 1);
        RenderSystem.defaultBlendFunc();
        RenderSystem.disableBlend();
        RenderSystem.enableDepthTest();
        g.pose().popPose();
    }
}

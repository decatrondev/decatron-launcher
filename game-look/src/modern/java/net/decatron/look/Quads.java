package net.decatron.look;

import com.mojang.blaze3d.vertex.VertexConsumer;
import net.minecraft.client.gui.GuiPipeline;
import net.minecraft.client.gui.navigation.ScreenRectangle;
import net.minecraft.client.gui.render.TextureSetup;
import net.minecraft.client.renderer.state.gui.GuiElementRenderState;
import org.joml.Matrix3x2fc;

/** Varios rectángulos con la misma imagen (o sin ella) enviados de una sola vez. Cada uno: x0, y0, x1, y1, u0, v0, u1, v1 y su color. */
record Quads(GuiPipeline pipeline, TextureSetup textureSetup, Matrix3x2fc pose, float[] at, int[] colors, int count, ScreenRectangle bounds)
    implements GuiElementRenderState {
    @Override public ScreenRectangle scissorArea() { return null; }

    @Override public void buildVertices(VertexConsumer v) {
        boolean textured = textureSetup.texure0() != null;
        for (int i = 0; i < count; i++) {
            int o = i * 8, c = colors[i];
            corner(v, textured, at[o], at[o + 1], at[o + 4], at[o + 5], c);
            corner(v, textured, at[o], at[o + 3], at[o + 4], at[o + 7], c);
            corner(v, textured, at[o + 2], at[o + 3], at[o + 6], at[o + 7], c);
            corner(v, textured, at[o + 2], at[o + 1], at[o + 6], at[o + 5], c);
        }
    }

    private void corner(VertexConsumer v, boolean textured, float x, float y, float u, float w, int color) {
        VertexConsumer p = v.addVertexWith2DPose(pose, x, y);
        if (textured) p = p.setUv(u, w);
        p.setColor(color);
    }
}

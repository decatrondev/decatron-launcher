package net.decatron.look;

import com.mojang.blaze3d.platform.NativeImage;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.textures.FilterMode;
import net.minecraft.client.gui.render.TextureSetup;
import net.minecraft.client.renderer.texture.TextureResources;

/** Una imagen en la tarjeta gráfica. Los colores de los puntos son siempre ARGB. */
final class Texture {
    private final TextureResources resources;
    final TextureSetup setup;

    Texture(NativeImage i) {
        resources = TextureResources.from2dImage(() -> "decatron-look", i, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.LINEAR));
        setup = TextureSetup.singleTexture(resources.textureView(), resources.sampler());
    }

    void close() { resources.close(); }

    static int get(NativeImage i, int x, int y) { return i.getPixel(x, y); }
    static void set(NativeImage i, int x, int y, int argb) { i.setPixel(x, y, argb); }
}

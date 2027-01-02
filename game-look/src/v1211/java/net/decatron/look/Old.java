package net.decatron.look;

import com.mojang.blaze3d.vertex.*;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.screens.ConfirmLinkScreen;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.client.resources.sounds.Sound;
import net.minecraft.client.sounds.JOrbisAudioStream;
import net.minecraft.client.sounds.LoopingAudioStream;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.ResourceLocation;
import net.minecraft.util.valueproviders.ConstantFloat;
import org.joml.Matrix4f;

/** Lo que cambia entre la 1.20.1 y la 1.21.1. */
public final class Old {
    private Old() {}

    static void draw(Matrix4f pose, boolean textured, float[] at, int[] colors, int n) {
        BufferBuilder b = Tesselator.getInstance().begin(VertexFormat.Mode.QUADS, textured ? DefaultVertexFormat.POSITION_TEX_COLOR : DefaultVertexFormat.POSITION_COLOR);
        for (int i = 0; i < n; i++) {
            int o = i * 8, c = colors[i];
            corner(b, pose, textured, at[o], at[o + 1], at[o + 4], at[o + 5], c);
            corner(b, pose, textured, at[o], at[o + 3], at[o + 4], at[o + 7], c);
            corner(b, pose, textured, at[o + 2], at[o + 3], at[o + 6], at[o + 7], c);
            corner(b, pose, textured, at[o + 2], at[o + 1], at[o + 6], at[o + 5], c);
        }
        BufferUploader.drawWithShader(b.buildOrThrow());
    }

    private static void corner(BufferBuilder b, Matrix4f pose, boolean textured, float x, float y, float u, float v, int color) {
        VertexConsumer p = b.addVertex(pose, x, y, 0);
        if (textured) p = p.setUv(u, v);
        p.setColor(color);
    }

    /** El fondo que pone el juego; en la pausa, el mundo borroso. */
    public static void background(Screen s, GuiGraphics g, int mouseX, int mouseY, float partial) { s.renderBackground(g, mouseX, mouseY, partial); }

    static Screen more(Screen parent, Component title, List<AbstractWidget> widgets) { return new MoreScreen(parent, title, widgets); }

    static void openLink(Screen from, String url) { ConfirmLinkScreen.confirmLinkNow(from, url, false); }

    static void connect(Screen parent, String name, String address) {
        ConnectScreen.startConnecting(parent, Minecraft.getInstance(), ServerAddress.parseString(address), new ServerData(name, address, ServerData.Type.OTHER), false, null);
    }

    static final ResourceLocation MUSIC = ResourceLocation.fromNamespaceAndPath(Music.SPACE, "music");

    static Sound sound() { return new Sound(MUSIC, ConstantFloat.of(1), ConstantFloat.of(1), 1, Sound.Type.FILE, true, false, 16); }

    public static LoopingAudioStream loop(java.io.InputStream in) throws java.io.IOException { return new LoopingAudioStream(JOrbisAudioStream::new, in); }
}

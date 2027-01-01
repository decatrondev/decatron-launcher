package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.*;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

/** La carga con la que abre el juego. Su método también la termina, así que se deja correr sin sus dibujos y el diseño va al final. */
@Mixin(LoadingOverlay.class)
abstract class LoadingOverlayMixin {
    @Shadow @Final private boolean fadeIn;
    @Shadow private float currentProgress;
    @Shadow private long fadeOutStart;
    @Unique private Stage decatronLook$stage;
    @Unique private boolean decatronLook$asked;

    @Inject(method = "registerTextures", at = @At("TAIL"))
    private static void decatronLook$prefetch(Minecraft mc, CallbackInfo ci) { Stage.prefetch(); }

    @Unique private boolean decatronLook$on() {
        if (!decatronLook$asked) { decatronLook$asked = true; decatronLook$stage = fadeIn ? null : Stage.loading(); }
        return decatronLook$stage != null && !Stage.broken();
    }

    @Redirect(method = "render", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/screens/Screen;render(Lnet/minecraft/client/gui/GuiGraphics;IIF)V"))
    private void decatronLook$behind(Screen s, GuiGraphics g, int mouseX, int mouseY, float partial) {
        if (decatronLook$on()) s.renderWithTooltip(g, -1, -1, partial); else s.render(g, mouseX, mouseY, partial);
    }

    @Redirect(method = "render", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/GuiGraphics;fill(Lnet/minecraft/client/renderer/RenderType;IIIII)V"))
    private void decatronLook$backdrop(GuiGraphics g, net.minecraft.client.renderer.RenderType type, int x0, int y0, int x1, int y1, int color) {
        if (!decatronLook$on()) g.fill(type, x0, y0, x1, y1, color);
    }

    @Redirect(method = "render", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/GuiGraphics;blit(Lnet/minecraft/resources/ResourceLocation;IIIIFFIIII)V"))
    private void decatronLook$logo(GuiGraphics g, net.minecraft.resources.ResourceLocation id, int x, int y, int w, int h, float u, float v, int uw, int vh, int tw, int th) {
        if (!decatronLook$on()) g.blit(id, x, y, w, h, u, v, uw, vh, tw, th);
    }

    @Inject(method = "drawProgressBar", at = @At("HEAD"), cancellable = true)
    private void decatronLook$noBar(GuiGraphics g, int x0, int y0, int x1, int y1, float alpha, CallbackInfo ci) { if (decatronLook$on()) ci.cancel(); }

    @Inject(method = "render", at = @At("TAIL"))
    private void decatronLook$design(GuiGraphics g, int mouseX, int mouseY, float partial, CallbackInfo ci) {
        if (!decatronLook$on()) return;
        float out = fadeOutStart < 0 ? -1 : (net.minecraft.Util.getMillis() - fadeOutStart) / 1000f;
        if (out < 2) decatronLook$stage.loading(new Canvas(g), out >= 0 ? 1 : currentProgress, out < 1 ? 1 : 2 - out);
    }

    // Sin diseño: solo el color de fondo y el de la barra. Quien pidió el fondo negro en los ajustes lo conserva

    @Redirect(method = "render", at = @At(value = "INVOKE", target = "Ljava/util/function/IntSupplier;getAsInt()I"))
    private int decatronLook$color(java.util.function.IntSupplier original) {
        Look l = Look.get();
        boolean own = l != null && l.accent >= 0 && !Minecraft.getInstance().options.darkMojangStudiosBackground().get();
        return own ? 0xFF000000 | Colors.backdrop(l.accent) : original.getAsInt();
    }

    @Redirect(method = "drawProgressBar", at = @At(value = "INVOKE", target = "Lnet/minecraft/util/FastColor$ARGB32;color(IIII)I"))
    private int decatronLook$bar(int alpha, int r, int g, int b) {
        Look l = Look.get();
        return l != null && l.accent >= 0 ? alpha << 24 | Colors.bar(l.accent) : net.minecraft.util.FastColor.ARGB32.color(alpha, r, g, b);
    }
}

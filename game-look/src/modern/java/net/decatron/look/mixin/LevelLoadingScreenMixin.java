package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

import net.minecraft.client.gui.Font;
import net.minecraft.client.multiplayer.LevelLoadTracker;
import net.minecraft.network.chat.Component;

/** «Cargando el terreno», igual que «Conectando…» para que no salte. En un mundo propio va el mapa de la carga del juego, y en los portales, su fondo. */
@Mixin(LevelLoadingScreen.class)
abstract class LevelLoadingScreenMixin extends Screen implements Stage.Sometimes {
    private LevelLoadingScreenMixin() { super(null); }

    @Shadow private LevelLoadTracker loadTracker;
    @Shadow private LevelLoadingScreen.Reason reason;

    @Override public boolean decatronLook$vanilla() { return loadTracker.statusView() != null || reason != LevelLoadingScreen.Reason.OTHER; }

    @Redirect(method = "extractRenderState", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/GuiGraphicsExtractor;centeredText(Lnet/minecraft/client/gui/Font;Lnet/minecraft/network/chat/Component;III)V"))
    private void decatronLook$status(GuiGraphicsExtractor g, Font font, Component text, int x, int y, int color) {
        Stage s = ((Stage.Owner) this).decatronLook$stage();
        if (s != null) s.status(text); else g.centeredText(font, text, x, y, color);
    }

    @Inject(method = "drawProgressBar", at = @At("HEAD"), cancellable = true)
    private void decatronLook$bar(GuiGraphicsExtractor g, int left, int top, int width, int height, float progress, CallbackInfo ci) {
        if (((Stage.Owner) this).decatronLook$stage() != null) ci.cancel();
    }

    @Inject(method = "extractRenderState", at = @At("TAIL"))
    private void decatronLook$header(GuiGraphicsExtractor g, CallbackInfo ci) {
        if (loadTracker.statusView() == null) Draw.header(new Canvas(g), font, width, height / 2 - 50);
    }
}

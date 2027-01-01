package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

import net.minecraft.client.gui.Font;
import net.minecraft.network.chat.Component;

/** «Conectando…» */
@Mixin(ConnectScreen.class)
abstract class ConnectScreenMixin extends Screen {
    private ConnectScreenMixin() { super(null); }

    @Redirect(method = "extractRenderState", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/GuiGraphicsExtractor;centeredText(Lnet/minecraft/client/gui/Font;Lnet/minecraft/network/chat/Component;III)V"))
    private void decatronLook$status(GuiGraphicsExtractor g, Font font, Component text, int x, int y, int color) {
        Stage s = ((Stage.Owner) this).decatronLook$stage();
        if (s != null) s.status(text); else g.centeredText(font, text, x, y, color);
    }

    @Inject(method = "extractRenderState", at = @At("TAIL"))
    private void decatronLook$header(GuiGraphicsExtractor g, CallbackInfo ci) {
        Draw.header(new Canvas(g), font, width, height / 2 - 50);
    }
}

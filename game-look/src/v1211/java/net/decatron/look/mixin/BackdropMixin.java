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

/** El paisaje que va detrás de casi todas las pantallas fuera de la partida. */
@Mixin({Screen.class, TitleScreen.class})
abstract class BackdropMixin {
    @Inject(method = "renderPanorama", at = @At("HEAD"), cancellable = true)
    private void decatronLook$background(GuiGraphics g, float partial, CallbackInfo ci) {
        Screen s = (Screen) (Object) this;
        Canvas c = new Canvas(g);
        if (Stage.behind(c) || Draw.background(c, s.width, s.height, s instanceof TitleScreen)) ci.cancel();
    }
}

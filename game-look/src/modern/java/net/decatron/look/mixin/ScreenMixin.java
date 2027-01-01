package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

/** El paisaje que va detrás de casi todas las pantallas fuera de la partida. */
@Mixin(Screen.class)
abstract class ScreenMixin {
    @Shadow public int width;
    @Shadow public int height;

    @Inject(method = "extractPanorama", at = @At("HEAD"), cancellable = true)
    private void decatronLook$background(GuiGraphicsExtractor g, CallbackInfo ci) {
        if (Draw.background(g, width, height, (Object) this instanceof TitleScreen)) ci.cancel();
    }
}

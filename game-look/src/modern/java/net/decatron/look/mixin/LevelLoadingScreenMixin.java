package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

/** «Cargando el terreno», igual que «Conectando…» para que no salte */
@Mixin(LevelLoadingScreen.class)
abstract class LevelLoadingScreenMixin extends Screen {
    private LevelLoadingScreenMixin() { super(null); }

    @Shadow private net.minecraft.client.multiplayer.LevelLoadTracker loadTracker;

    @Inject(method = "extractRenderState", at = @At("TAIL"))
    private void decatronLook$header(GuiGraphicsExtractor g, CallbackInfo ci) {
        if (loadTracker.statusView() != null) return;   // mundo propio: ahí va el mapa de la carga
        Draw.header(g, font, width, height / 2 - 50);
    }
}

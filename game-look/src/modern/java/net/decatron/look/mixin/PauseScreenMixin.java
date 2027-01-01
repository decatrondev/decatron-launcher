package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

/** Logo pequeño y nombre encima del título de la pausa. */
@Mixin(PauseScreen.class)
abstract class PauseScreenMixin extends Screen {
    private PauseScreenMixin() { super(null); }

    @Shadow @Final private boolean showPauseMenu;

    @Inject(method = "extractRenderState", at = @At("TAIL"))
    private void decatronLook$line(GuiGraphicsExtractor g, CallbackInfo ci) {
        if (showPauseMenu && !Stage.has(Design.Scene.PAUSE)) Draw.line(new Canvas(g), font, width / 2, 22, 24, width - 20);
    }
}

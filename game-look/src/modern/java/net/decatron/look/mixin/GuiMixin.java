package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Gui;

/** Al empezar a jugar se suelta todo lo que no sea de la pausa. */
@Mixin(Gui.class)
abstract class GuiMixin {
    @Shadow @Final private Minecraft minecraft;

    @Inject(method = "setScreen", at = @At("TAIL"))
    private void decatronLook$world(Screen screen, CallbackInfo ci) {
        if (screen == null && minecraft.level != null) Stage.enterWorld();
    }
}

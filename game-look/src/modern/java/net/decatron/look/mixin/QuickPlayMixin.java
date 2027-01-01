package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

/** La dirección se sabe desde que abre el juego: así la carga ya prepara «Conectando». */
@Mixin(targets = "net.minecraft.client.main.GameConfig$QuickPlayMultiplayerData")
abstract class QuickPlayMixin {
    @Inject(method = "<init>", at = @At("RETURN"))
    private void decatronLook$remember(String address, CallbackInfo ci) { Server.address = address; }
}

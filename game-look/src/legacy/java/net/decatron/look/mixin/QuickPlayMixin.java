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

/** La dirección se sabe desde que abre el juego: así la carga ya prepara «Conectando». */
@Mixin(targets = "net.minecraft.client.main.GameConfig$QuickPlayData")
abstract class QuickPlayMixin {
    @Inject(method = "<init>", at = @At("RETURN"))
    private void decatronLook$remember(String path, String world, String server, String realm, CallbackInfo ci) { if (server != null && !server.isBlank()) Server.address = server; }
}

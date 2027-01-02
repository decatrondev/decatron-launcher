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

@Mixin(Minecraft.class)
abstract class MinecraftMixin {
    @Shadow public net.minecraft.client.multiplayer.ClientLevel level;

    @Inject(method = "createTitle", at = @At("RETURN"), cancellable = true)
    private void decatronLook$title(CallbackInfoReturnable<String> cir) {
        Look l = Look.get();
        if (l != null) cir.setReturnValue(l.title(cir.getReturnValue()));
    }

    /** Al empezar a jugar se suelta todo lo que no sea de la pausa. */
    @Inject(method = "setScreen", at = @At("TAIL"))
    private void decatronLook$world(Screen screen, CallbackInfo ci) {
        if (screen == null && level != null) Stage.enterWorld();
    }

    /** Al final de cada vuelta del juego, también con la pantalla de carga puesta. */
    @Inject(method = "tick", at = @At("TAIL"))
    private void decatronLook$music(CallbackInfo ci) { Music.tick(); }
}

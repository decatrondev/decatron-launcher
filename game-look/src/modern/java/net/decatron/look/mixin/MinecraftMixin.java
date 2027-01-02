package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

import net.minecraft.client.Minecraft;

@Mixin(Minecraft.class)
abstract class MinecraftMixin {
    @Inject(method = "createTitle", at = @At("RETURN"), cancellable = true)
    private void decatronLook$title(CallbackInfoReturnable<String> cir) {
        Look l = Look.get();
        if (l != null) cir.setReturnValue(l.title(cir.getReturnValue()));
    }

    /** Al desconectarse se vuelve al menú de la serie y no a la lista de servidores, que sigue en «Multijugador». */
    @ModifyArg(method = "disconnectFromWorld", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/Gui;setScreen(Lnet/minecraft/client/gui/screens/Screen;)V"))
    private Screen decatronLook$menu(Screen next) {
        return next instanceof net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen && Server.address != null && Stage.has(Design.Scene.MENU) ? new TitleScreen() : next;
    }

    /** Al final de cada vuelta del juego, también con la pantalla de carga puesta. */
    @Inject(method = "tick", at = @At("TAIL"))
    private void decatronLook$music(CallbackInfo ci) { Music.tick(); }
}

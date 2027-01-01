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

import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;

@Mixin(PauseScreen.class)
abstract class PauseScreenMixin extends Screen implements Stage.Sometimes {
    private PauseScreenMixin() { super(null); }

    @Shadow @Final private boolean showPauseMenu;

    /** F3+Esc: la pausa sin menú es la del juego. */
    @Override public boolean decatronLook$vanilla() { return !showPauseMenu; }

    /** Logo pequeño y nombre encima del título de la pausa. */
    @Inject(method = "render", at = @At("TAIL"))
    private void decatronLook$line(GuiGraphics g, int mouseX, int mouseY, float partial, CallbackInfo ci) {
        if (showPauseMenu && !Stage.has(Design.Scene.PAUSE)) Draw.line(new Canvas(g), font, width / 2, 22, 24, width - 20);
    }

    /** Al desconectarse se vuelve al menú de la serie y no a la lista de servidores, que sigue en «Multijugador». */
    @ModifyArg(method = "onDisconnect", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/Minecraft;setScreen(Lnet/minecraft/client/gui/screens/Screen;)V"))
    private Screen decatronLook$menu(Screen next) {
        return next instanceof JoinMultiplayerScreen && Server.address != null && Stage.has(Design.Scene.MENU) ? new TitleScreen() : next;
    }
}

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

/** «Cargando el terreno», igual que «Conectando…» para que no salte. En un mundo propio es la del juego. */
@Mixin(ReceivingLevelScreen.class)
abstract class ReceivingLevelScreenMixin extends Screen implements StatusSource, Stage.Sometimes {
    private ReceivingLevelScreenMixin() { super(null); }

    @Override public boolean decatronLook$vanilla() { return Minecraft.getInstance().hasSingleplayerServer(); }

    @Override public Component decatronLook$status() { return Component.translatable("multiplayer.downloadingTerrain"); }

    @Inject(method = "render", at = @At("TAIL"))
    private void decatronLook$header(GuiGraphics g, int mouseX, int mouseY, float partial, CallbackInfo ci) { Draw.header(new Canvas(g), font, width, height / 2 - 50); }
}

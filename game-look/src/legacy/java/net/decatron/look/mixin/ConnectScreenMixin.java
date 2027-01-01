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

/** «Conectando…» */
@Mixin(ConnectScreen.class)
abstract class ConnectScreenMixin extends Screen implements StatusSource {
    private ConnectScreenMixin() { super(null); }

    @Shadow private Component status;
    @Unique private long decatronLook$said;

    /** El narrador repite que está entrando, como en la pantalla del juego. */
    @Override public Component decatronLook$status() {
        long now = System.currentTimeMillis();
        if (now - decatronLook$said > 2000) { decatronLook$said = now; minecraft.getNarrator().sayNow(Component.translatable("narrator.joining")); }
        return status;
    }

    @Inject(method = "render", at = @At("TAIL"))
    private void decatronLook$header(GuiGraphics g, int mouseX, int mouseY, float partial, CallbackInfo ci) { Draw.header(new Canvas(g), font, width, height / 2 - 50); }
}

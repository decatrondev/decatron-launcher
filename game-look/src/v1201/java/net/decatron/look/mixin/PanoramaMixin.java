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

import net.minecraft.client.renderer.PanoramaRenderer;

/** El paisaje del menú principal. */
@Mixin(TitleScreen.class)
abstract class PanoramaMixin {
    @Redirect(method = "render", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/renderer/PanoramaRenderer;render(FF)V"))
    private void decatronLook$panorama(PanoramaRenderer p, float partial, float alpha, GuiGraphics g, int mouseX, int mouseY, float same) {
        Screen s = (Screen) (Object) this;
        if (!Draw.background(new Canvas(g), s.width, s.height, true)) p.render(partial, alpha);
    }
}

package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

import net.minecraft.client.Minecraft;
import net.minecraft.client.quickplay.QuickPlay;

@Mixin(QuickPlay.class)
abstract class QuickPlayMixin {
    @Inject(method = "joinMultiplayerWorld", at = @At("HEAD"))
    private static void decatronLook$remember(Minecraft minecraft, String address, CallbackInfo ci) {
        Server.address = address;
    }
}

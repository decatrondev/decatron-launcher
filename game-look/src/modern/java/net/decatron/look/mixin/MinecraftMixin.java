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
}

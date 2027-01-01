package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

import java.util.function.IntSupplier;
import net.minecraft.client.Minecraft;
import net.minecraft.util.ARGB;

/** Solo el color de fondo y el de la barra: el logo de Mojang no se toca. Quien pidió el fondo negro en los ajustes lo conserva. */
@Mixin(LoadingOverlay.class)
abstract class LoadingOverlayMixin {
    @Redirect(method = "extractRenderState", at = @At(value = "INVOKE", target = "Ljava/util/function/IntSupplier;getAsInt()I"))
    private int decatronLook$color(IntSupplier original) {
        Look l = Look.get();
        boolean own = l != null && l.accent >= 0 && !Minecraft.getInstance().options.darkMojangStudiosBackground().get();
        return own ? 0xFF000000 | Colors.backdrop(l.accent) : original.getAsInt();
    }

    @Redirect(method = "extractProgressBar", at = @At(value = "INVOKE", target = "Lnet/minecraft/util/ARGB;color(IIII)I"))
    private int decatronLook$bar(int alpha, int r, int g, int b) {
        Look l = Look.get();
        return l != null && l.accent >= 0 ? alpha << 24 | Colors.bar(l.accent) : ARGB.color(alpha, r, g, b);
    }
}

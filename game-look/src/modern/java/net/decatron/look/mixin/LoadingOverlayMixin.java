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

/** Con diseño, la carga entera (el logo de Mojang siempre está). Sin él, solo el color de fondo y el de la barra. Quien pidió el fondo negro en los ajustes lo conserva. */
@Mixin(LoadingOverlay.class)
abstract class LoadingOverlayMixin {
    @Shadow @Final private Minecraft minecraft;
    @Shadow @Final private boolean fadeIn;
    @Shadow private float currentProgress;
    @Shadow private float fadeOutAnim() { return 0; }
    @Unique private Stage decatronLook$stage;
    @Unique private boolean decatronLook$asked;

    @Inject(method = "registerTextures", at = @At("TAIL"))
    private static void decatronLook$prefetch(net.minecraft.client.renderer.texture.TextureManager textures, CallbackInfo ci) { Stage.prefetch(); }

    /** La carga con la que abre el juego. Cuando se recargan los recursos ya jugando, es la de Minecraft. */
    @Inject(method = "extractRenderState", at = @At("HEAD"), cancellable = true)
    private void decatronLook$design(GuiGraphicsExtractor g, CallbackInfo ci) {
        if (!decatronLook$asked) { decatronLook$asked = true; decatronLook$stage = fadeIn ? null : Stage.loading(); }
        if (decatronLook$stage == null || Stage.broken()) return;
        float out = fadeOutAnim();
        if (out >= 1) {
            Screen s = minecraft.gui.screen();
            if (s != null) g.extractWithoutMouse(() -> s.extractRenderStateWithTooltipAndSubtitles(g)); else minecraft.gui.hud.extractDeferredSubtitles();
            g.nextStratum();
        }
        if (decatronLook$stage.loading(new Canvas(g), out >= 0 ? 1 : currentProgress, out < 1 ? 1 : 2 - Math.min(2, out)) || out >= 1) ci.cancel();
    }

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

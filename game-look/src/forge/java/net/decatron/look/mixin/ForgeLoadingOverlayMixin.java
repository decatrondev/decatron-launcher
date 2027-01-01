package net.decatron.look.mixin;

import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.blaze3d.vertex.BufferUploader;
import com.mojang.blaze3d.vertex.VertexSorting;
import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.Screen;
import net.minecraftforge.client.loading.ForgeLoadingOverlay;
import org.joml.Matrix4f;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

/** La pantalla de carga propia de Forge: sigue llevando el avance y terminando la carga, pero lo que se ve es el diseño. */
@Mixin(ForgeLoadingOverlay.class)
abstract class ForgeLoadingOverlayMixin {
    @Shadow(remap = false) private long fadeOutStart;
    @Shadow(remap = false) @Final private net.minecraft.server.packs.resources.ReloadInstance reload;
    @Unique private Stage decatronLook$stage;
    @Unique private boolean decatronLook$asked;
    @Unique private float decatronLook$progress;
    @Unique private final Matrix4f decatronLook$projection = new Matrix4f(), decatronLook$model = new Matrix4f();

    @Unique private boolean decatronLook$on() {
        if (!decatronLook$asked) { decatronLook$asked = true; decatronLook$stage = Stage.loading(); }
        return decatronLook$stage != null && !Stage.broken();
    }

    /** Su método cambia las medidas de la pantalla y no las devuelve. */
    @Inject(method = "render", at = @At("HEAD"))
    private void decatronLook$remember(GuiGraphics g, int mouseX, int mouseY, float partial, CallbackInfo ci) {
        decatronLook$projection.set(RenderSystem.getProjectionMatrix());
        decatronLook$model.set(RenderSystem.getModelViewMatrix());
    }

    @Redirect(method = "render", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/screens/Screen;render(Lnet/minecraft/client/gui/GuiGraphics;IIF)V"))
    private void decatronLook$behind(Screen s, GuiGraphics g, int mouseX, int mouseY, float partial) {
        if (decatronLook$on()) s.renderWithTooltip(g, -1, -1, partial); else s.render(g, mouseX, mouseY, partial);
    }

    @Redirect(method = "render", at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/BufferUploader;drawWithShader(Lcom/mojang/blaze3d/vertex/BufferBuilder$RenderedBuffer;)V"))
    private void decatronLook$hide(com.mojang.blaze3d.vertex.BufferBuilder.RenderedBuffer b) {
        if (decatronLook$on()) b.release(); else BufferUploader.drawWithShader(b);
    }

    @Inject(method = "render", at = @At("TAIL"))
    private void decatronLook$design(GuiGraphics g, int mouseX, int mouseY, float partial, CallbackInfo ci) {
        if (!decatronLook$on()) return;
        RenderSystem.setProjectionMatrix(decatronLook$projection, VertexSorting.ORTHOGRAPHIC_Z);
        RenderSystem.getModelViewMatrix().set(decatronLook$model);
        float out = fadeOutStart < 0 ? -1 : (net.minecraft.Util.getMillis() - fadeOutStart) / 1000f;
        decatronLook$progress = decatronLook$progress * .95f + reload.getActualProgress() * .05f;
        if (out < 2) decatronLook$stage.loading(new Canvas(g), out >= 0 ? 1 : decatronLook$progress, out < 1 ? 1 : 2 - out);
    }
}
